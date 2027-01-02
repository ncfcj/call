package br.com.callserver.app

import android.content.ContentResolver
import android.content.ContentValues
import android.graphics.BitmapFactory
import android.os.Environment
import android.provider.MediaStore
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import java.io.IOException
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.call_mobile.AppException
import uniffi.call_mobile.ChatImage
import uniffi.call_mobile.ChatMessage
import uniffi.call_mobile.Delivery
import uniffi.call_mobile.Size as PixelSize
import uniffi.call_mobile.uploadSize

/** O que se ouve de uma mensagem: o texto, quantas imagens há com ele e se ele mudou. */
fun ChatMessage.spoken(): String {
    val count = when (images.size) {
        0 -> null
        1 -> "1 imagem"
        else -> "${images.size} imagens"
    }
    return listOfNotNull(text.ifEmpty { null }, count, "editada".takeIf { edited }).joinToString(", ")
}

/** Uma miniatura, cortada para encher o espaço. Enquanto ela não vem, o lugar já é o dela. */
@Composable
fun Thumb(id: String, modifier: Modifier = Modifier) {
    val picture = rememberPicture(Picture.THUMB, id)
    val place = modifier.clip(CORNER).background(Colors.raised)
    if (picture == null) {
        Box(place, Alignment.Center) { Glyph(R.drawable.ic_image, null, Colors.muted) }
    } else {
        Image(
            picture, null, place,
            contentScale = ContentScale.Crop, filterQuality = FilterQuality.Medium,
        )
    }
}

/** A largura das imagens numa mensagem, em dp, e a maior altura de uma sozinha. */
private const val WIDEST = 300f
private const val TALLEST = 320f
private const val TOUCH = 48f

/**
 * A proporção e a largura, em dp, de uma imagem sozinha na mensagem. Inteira, sem crescer além do
 * tamanho dela; só as muito compridas perdem as pontas, para sobrar onde tocar.
 */
fun alone(width: Int, height: Int): Pair<Float, Float> {
    val shape = (width.toFloat() / height).coerceIn(0.4f, 4f)
    val own = maxOf(width.toFloat(), TOUCH * maxOf(shape, 1f))
    return shape to minOf(own, WIDEST, TALLEST * shape)
}

/** As imagens de uma mensagem: uma sozinha, inteira; mais de uma, em quadrados, duas por linha. */
@Composable
fun MessageImages(message: ChatMessage, onOpen: (index: Int) -> Unit) {
    val images = message.images
    if (images.isEmpty()) return
    val sending = message.delivery == Delivery.SENDING
    @Composable
    fun Piece(index: Int, modifier: Modifier) {
        val name = if (images.size == 1) "Imagem" else "Imagem ${index + 1} de ${images.size}"
        Box(
            modifier.clickable(onClickLabel = "abrir") { onOpen(index) }
                .semantics { contentDescription = name },
            Alignment.Center,
        ) {
            Thumb(images[index].id, Modifier.fillMaxSize().alpha(if (sending) 0.5f else 1f))
            if (sending) CircularProgressIndicator(Modifier.size(32.dp))
        }
    }
    Box(Modifier.padding(vertical = 4.dp)) {
        if (images.size == 1) {
            val (shape, width) = images[0].run { alone(width.toInt(), height.toInt()) }
            Piece(0, Modifier.widthIn(max = width.dp).fillMaxWidth().aspectRatio(shape))
        } else {
            Column(Modifier.widthIn(max = WIDEST.dp), Arrangement.spacedBy(4.dp)) {
                for (row in images.indices.chunked(2)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        for (index in row) Piece(index, Modifier.weight(1f).aspectRatio(1f))
                        if (row.size == 1) Spacer(Modifier.weight(1f))
                    }
                }
            }
        }
    }
}

/** As imagens de uma mensagem na tela inteira. `which` é a conversa, a mensagem e a imagem. */
@Composable
fun ImagesScreen(store: Store, nav: Nav, which: String) {
    val (channel, id, first) = which.split('/')
    val found by store.watch(which) { chat(channel)?.messages?.find { it.id == id } }
    val message = found
    if (message == null || message.images.isEmpty()) {
        // A mensagem expirou, ou acabou de ganhar o id do servidor.
        LaunchedEffect(Unit) { nav.back() }
        return
    }
    val images = message.images
    val resolver = LocalContext.current.contentResolver
    val scope = rememberCoroutineScope()
    val pager = rememberPagerState(first.toInt().coerceIn(images.indices)) { images.size }
    val files = remember { mutableStateMapOf<String, ByteArray>() }
    var controls by remember { mutableStateOf(true) }
    WholeScreen(wide = false)
    OnVideo {
        Box(Modifier.fillMaxSize().background(Color.Black)) {
            HorizontalPager(pager, Modifier.fillMaxSize(), key = { images[it].id }) { page ->
                val name = "Imagem ${page + 1} de ${images.size}, de ${message.author}"
                FullImage(store, images[page], name, files, { controls = true }) {
                    controls = !controls
                }
            }
            if (controls) {
                val title = when (images.size) {
                    1 -> message.author
                    else -> "${message.author} (${pager.currentPage + 1} de ${images.size})"
                }
                FullBar(title, "Fechar a imagem", nav::back) {
                    val jpeg = files[images[pager.currentPage].id]
                    GlyphButton(R.drawable.ic_save, "Salvar na galeria", enabled = jpeg != null) {
                        scope.launch {
                            val saved = jpeg != null && saveImage(resolver, jpeg, message.atMs)
                            store.notice(
                                if (saved) "Imagem salva na galeria." else "Não consegui salvar a imagem.",
                            )
                        }
                    }
                }
            }
        }
    }
}

/** Uma imagem inteira, que se aumenta com dois dedos ou dois toques. O arquivo vai para [files]. */
@Composable
private fun FullImage(
    store: Store,
    image: ChatImage,
    name: String,
    files: MutableMap<String, ByteArray>,
    onShowControls: () -> Unit,
    onTap: () -> Unit,
) = BoxWithConstraints(Modifier.fillMaxSize(), Alignment.Center) {
    var round by remember { mutableIntStateOf(0) }
    var failed by remember { mutableStateOf(false) }
    // A miniatura, borrada, até a inteira chegar.
    var picture by remember { mutableStateOf(store.pictures.ready(image.id)) }
    val whole = image.id in files
    LaunchedEffect(round) {
        failed = false
        val (jpeg, opened) = try {
            val jpeg = store.app.image(image.id)
            jpeg to withContext(Dispatchers.Default) { openWhole(jpeg, image) }
        } catch (_: AppException) {
            null to null
        }
        if (jpeg == null || opened == null) {
            failed = true
        } else {
            picture = opened
            files[image.id] = jpeg
        }
    }
    DisposableEffect(Unit) { onDispose { files -= image.id } }

    val room = Size(constraints.maxWidth.toFloat(), constraints.maxHeight.toFloat())
    val size = fit(IntSize(image.width.toInt(), image.height.toInt()), room)
    var zoom by remember(room) { mutableStateOf(Zoom()) }
    val center = Offset(room.width / 2, room.height / 2)
    val gestures = Modifier.fillMaxSize()
        .pointerInput(room) {
            // Sem aumento, um dedo só passa para a imagem ao lado.
            detectZoom({ zoom.scale > 1f }) { at, pan, by ->
                zoom = zoom.change(by, at - center, pan, size, room)
            }
        }
        .pointerInput(room) {
            detectTapGestures(
                onDoubleTap = { at ->
                    zoom = if (zoom.scale > 1f) {
                        Zoom()
                    } else {
                        zoom.change(TAP_ZOOM, at - center, Offset.Zero, size, room)
                    }
                },
                onTap = { onTap() },
            )
        }
        .semantics {
            contentDescription = name
            onClick("mostrar os botões") {
                onShowControls()
                true
            }
        }
    Box(gestures, Alignment.Center) {
        picture?.let {
            Image(
                it, null,
                Modifier.fillMaxSize().graphicsLayer {
                    scaleX = zoom.scale
                    scaleY = zoom.scale
                    translationX = zoom.offset.x
                    translationY = zoom.offset.y
                },
                contentScale = ContentScale.Fit,
                filterQuality = FilterQuality.Medium,
            )
        }
    }
    when {
        failed -> Column(
            Modifier.background(Color.Black.copy(alpha = 0.6f), CORNER).padding(16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text("Não consegui abrir a imagem.")
            TextButton({ round += 1 }) { Text("Tentar de novo") }
        }

        !whole -> CircularProgressIndicator()
    }
}

/** Dois dedos, ou um só quando [zoomed]: aumentar e andar em volta de `at`. O resto passa adiante. */
private suspend fun PointerInputScope.detectZoom(
    zoomed: () -> Boolean,
    onChange: (at: Offset, pan: Offset, by: Float) -> Unit,
) = awaitEachGesture {
    awaitFirstDown(requireUnconsumed = false)
    // O tremor de um dedo parado não é arrasto: sem isto, os dois toques não valeriam.
    var moved = Offset.Zero
    do {
        val event = awaitPointerEvent()
        val fingers = event.changes.count { it.pressed && it.previousPressed }
        moved += event.calculatePan()
        val dragging = zoomed() && moved.getDistance() > viewConfiguration.touchSlop
        if (fingers > 1 || (fingers == 1 && dragging)) {
            onChange(event.calculateCentroid(), event.calculatePan(), event.calculateZoom())
            event.changes.forEach { if (it.positionChanged()) it.consume() }
        }
    } while (event.changes.any { it.pressed })
}

/** Só abre o que tem o tamanho anunciado na mensagem, e dentro do limite: o arquivo vem de outra pessoa. */
fun openWhole(jpeg: ByteArray, image: ChatImage): ImageBitmap? {
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(jpeg, 0, jpeg.size, options)
    val announced = image.width.toInt() to image.height.toInt()
    if (options.outWidth to options.outHeight != announced) return null
    if (uploadSize(image.width, image.height) != PixelSize(image.width, image.height)) return null
    options.inJustDecodeBounds = false
    val bitmap = BitmapFactory.decodeByteArray(jpeg, 0, jpeg.size, options) ?: return null
    // Fica nítida também encolhida na tela.
    bitmap.setHasMipMap(true)
    return bitmap.asImageBitmap()
}

private val FILE_NAME = DateTimeFormatter.ofPattern("'imagem'-yyyy-MM-dd-HHmmss'.jpg'")

/** Põe a imagem na galeria, na pasta Call. Desde o Android 10, sem pedir permissão. */
suspend fun saveImage(resolver: ContentResolver, jpeg: ByteArray, atMs: Long): Boolean =
    withContext(Dispatchers.IO) {
        val name = FILE_NAME.format(Instant.ofEpochMilli(atMs).atZone(ZoneId.systemDefault()))
        val values = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, name)
            put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
            put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/Call")
            // Ninguém a vê pela metade.
            put(MediaStore.Images.Media.IS_PENDING, 1)
        }
        val images = MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        try {
            val uri = resolver.insert(images, values) ?: return@withContext false
            try {
                checkNotNull(resolver.openOutputStream(uri)).use { it.write(jpeg) }
                val done = ContentValues().apply { put(MediaStore.Images.Media.IS_PENDING, 0) }
                resolver.update(uri, done, null, null)
                true
            } catch (_: IOException) {
                resolver.delete(uri, null, null)
                false
            }
        } catch (_: IllegalStateException) {
            // Sem espaço, ou com o armazenamento fora do ar.
            false
        }
    }
