package br.com.callserver.app

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.ColorSpace
import android.graphics.ImageDecoder
import android.net.Uri
import android.util.LruCache
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.core.graphics.createBitmap
import androidx.core.graphics.scale
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.withStarted
import java.io.IOException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.call_mobile.AppException
import uniffi.call_mobile.Framed
import uniffi.call_mobile.Size

/** As imagens que o app mostra pequenas. */
enum class Picture { PHOTO, BANNER, THUMB }

/**
 * As fotos, os banners e as miniaturas prontos para desenhar. O miolo guarda os arquivos; aqui, só
 * os abertos.
 */
class Pictures(
    private val working: CoroutineDispatcher = Dispatchers.Default,
    private val load: suspend (Picture, String) -> ByteArray,
) {
    private val kept = object : LruCache<String, ImageBitmap>(MEMORY) {
        override fun sizeOf(id: String, picture: ImageBitmap) = picture.width * picture.height * 4
    }

    /** Uma por vez em cada fila, e a mesma imagem sempre na mesma: ninguém a busca duas vezes. */
    private val queues = List(4) { Mutex() }

    fun ready(id: String): ImageBitmap? = kept[id]

    /** `null` se não veio agora, ou se não é uma imagem que dê para abrir. */
    suspend fun get(kind: Picture, id: String): ImageBitmap? = withContext(working) {
        queues[Math.floorMod(id.hashCode(), queues.size)].withLock {
            kept[id] ?: try {
                open(load(kind, id))?.also { kept.put(id, it) }
            } catch (_: AppException) {
                null
            }
        }
    }

    private fun open(jpeg: ByteArray): ImageBitmap? {
        val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(jpeg, 0, jpeg.size, options)
        // O servidor só manda imagens pequenas; nada maior ocupa a memória.
        if (options.outWidth !in 1..LARGEST || options.outHeight !in 1..LARGEST) return null
        options.inJustDecodeBounds = false
        val bitmap = BitmapFactory.decodeByteArray(jpeg, 0, jpeg.size, options) ?: return null
        // Fica nítida também num avatar bem menor que ela.
        bitmap.setHasMipMap(true)
        return bitmap.asImageBitmap()
    }

    private companion object {
        /** Umas 30 miniaturas, ou 190 fotos. */
        const val MEMORY = 48 * 1024 * 1024
        const val LARGEST = 1024
    }
}

val LocalPictures = staticCompositionLocalOf<Pictures?> { null }

/** A imagem `id`, assim que ela vier. Sem rede, tenta de novo cada vez mais devagar. */
@Composable
fun rememberPicture(kind: Picture, id: String?): ImageBitmap? {
    val pictures = LocalPictures.current
    if (id == null || pictures == null) return null
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    var picture by remember(id) { mutableStateOf(pictures.ready(id)) }
    LaunchedEffect(id) {
        var wait = 2_000L
        while (picture == null) {
            // Com o app atrás de outro, ninguém está olhando.
            lifecycle.withStarted {}
            picture = pictures.get(kind, id)
            if (picture == null) delay(wait)
            wait = (wait * 2).coerceAtMost(60_000)
        }
    }
    return picture
}

/** O tamanho `width` por `height`, reduzido para o maior lado não passar de `side`. */
fun shrink(width: Int, height: Int, side: Int): Size {
    val largest = maxOf(width, height, side).toLong()
    fun fit(v: Int) = (v * side / largest).coerceAtLeast(1).toUInt()
    return Size(fit(width), fit(height))
}

/** Cabe a foto de 200 megapixels de um celular; mais que isso é um arquivo feito para travar. */
private const val MOST_PIXELS = 250_000_000L

/**
 * Abre a imagem escolhida, já em pé e no tamanho que [fit] der para o dela. O que é transparente
 * ganha a cor [behind], como os outros vão ver.
 */
suspend fun openChosen(
    resolver: ContentResolver,
    uri: Uri,
    behind: Int,
    fit: (width: Int, height: Int) -> Size,
): Bitmap? =
    withContext(Dispatchers.IO) {
        try {
            val source = ImageDecoder.createSource(resolver, uri)
            val opened = ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
                val (width, height) = info.size.width to info.size.height
                if (width.toLong() * height > MOST_PIXELS) throw IOException("imagem grande demais")
                // Na memória da placa de vídeo, não daria para ler os pixels.
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                // As cores mais vivas de algumas câmeras sairiam trocadas no aparelho dos outros.
                decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB))
                val target = fit(width, height)
                decoder.setTargetSize(target.width.toInt(), target.height.toInt())
            }
            if (opened.hasAlpha()) opened.over(behind) else opened
        } catch (_: IOException) {
            null
        } catch (_: SecurityException) {
            // A permissão que o seletor deu a esta imagem já acabou.
            null
        }
    }

private fun Bitmap.over(behind: Int): Bitmap {
    val flat = createBitmap(width, height)
    Canvas(flat).run {
        drawColor(behind)
        drawBitmap(this@over, 0f, 0f, null)
    }
    return flat
}

/** O pedaço [framed] no tamanho [output], em três bytes por pixel: vermelho, verde e azul. */
fun Bitmap.cut(framed: Framed, output: Size): ByteArray {
    val (width, height) = output.width.toInt() to output.height.toInt()
    var piece = Bitmap.createBitmap(
        this, framed.x.toInt(), framed.y.toInt(), framed.width.toInt(), framed.height.toInt(),
    )
    // Pela metade de cada vez: de uma vez só, a redução pularia pixels e a foto sairia serrilhada.
    while (piece.width != width || piece.height != height) {
        val (w, h) = maxOf(piece.width / 2, width) to maxOf(piece.height / 2, height)
        piece = piece.scale(w, h)
    }
    val pixels = IntArray(width * height)
    piece.getPixels(pixels, 0, width, 0, 0, width, height)
    val rgb = ByteArray(pixels.size * 3)
    pixels.forEachIndexed { i, pixel ->
        rgb[i * 3] = (pixel shr 16).toByte()
        rgb[i * 3 + 1] = (pixel shr 8).toByte()
        rgb[i * 3 + 2] = pixel.toByte()
    }
    return rgb
}
