package br.com.callserver.app

import android.graphics.Bitmap
import android.graphics.Color
import androidx.core.net.toUri
import java.io.ByteArrayOutputStream
import java.io.File
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import uniffi.call_mobile.AppException
import uniffi.call_mobile.Framed
import uniffi.call_mobile.Size

fun picture(width: Int, height: Int, color: Int): Bitmap =
    Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).apply { eraseColor(color) }

fun Bitmap.bytes(format: Bitmap.CompressFormat = Bitmap.CompressFormat.PNG): ByteArray =
    ByteArrayOutputStream().also { compress(format, 100, it) }.toByteArray()

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class PicturesTest {
    private val resolver get() = RuntimeEnvironment.getApplication().contentResolver
    private val photo = Picture.PHOTO

    private fun small(width: Int, height: Int) = shrink(width, height, 2_048)

    private fun file(bytes: ByteArray) =
        File.createTempFile("escolhida", "").apply { writeBytes(bytes) }.toUri()

    @Test
    fun `a mesma foto pedida por varias linhas desce uma vez`() = runBlocking {
        val asked = mutableListOf<String>()
        val gate = CompletableDeferred<Unit>()
        val pictures = Pictures(Dispatchers.Unconfined) { _, id ->
            asked += id
            gate.await()
            picture(256, 256, Color.RED).bytes()
        }
        val rows = List(5) { async(Dispatchers.Unconfined) { pictures.get(photo, "a") } }
        gate.complete(Unit)
        assertTrue(rows.awaitAll().all { it != null })
        assertEquals(listOf("a"), asked)
        assertNotNull(pictures.ready("a"))
    }

    @Test
    fun `o que nao da para mostrar fica nas iniciais, e pode vir depois`() = runBlocking {
        var bytes: ByteArray? = null
        val pictures = Pictures(Dispatchers.Unconfined) { _, _ ->
            bytes ?: throw AppException.Refused("sem conexão")
        }
        assertNull(pictures.get(photo, "a"))
        bytes = byteArrayOf(1, 2, 3)
        assertNull(pictures.get(photo, "a"))
        bytes = picture(3_000, 10, Color.RED).bytes()
        assertNull("grande demais para um perfil", pictures.get(photo, "a"))
        bytes = picture(256, 256, Color.RED).bytes()
        assertNotNull(pictures.get(photo, "a"))
    }

    @Test
    fun `a imagem escolhida cabe na memoria e nao tem transparencia`() = runBlocking {
        val clear = file(picture(40, 20, Color.TRANSPARENT).bytes())
        val opened = openChosen(resolver, clear, Color.BLUE, ::small)!!
        assertEquals(Color.BLUE, opened.getPixel(10, 10))
        val long = file(picture(4_096, 100, Color.RED).bytes())
        val small = openChosen(resolver, long, Color.BLUE, ::small)!!
        assertEquals(2_048 to 50, small.width to small.height)
        assertEquals(Color.RED, small.getPixel(9, 9))
        assertNull(openChosen(resolver, file("não é imagem".toByteArray()), Color.BLUE, ::small))
        assertNull(openChosen(resolver, "file:///nao/existe".toUri(), Color.BLUE, ::small))
    }

    @Test
    fun `sobem os pixels do pedaco escolhido, em vermelho, verde e azul`() {
        // Metade esquerda laranja, metade direita azul.
        val whole = picture(600, 300, Color.rgb(200, 100, 50))
        for (y in 0 until 300) for (x in 300 until 600) whole.setPixel(x, y, Color.rgb(1, 2, 3))
        val square = Size(256u, 256u)
        fun colors(framed: Framed, size: Size = square) = whole.cut(framed, size).let { rgb ->
            assertEquals((size.width * size.height * 3u).toInt(), rgb.size)
            rgb.toList().chunked(3).map { p -> p.map { it.toInt() and 0xFF } }
        }
        assertEquals(setOf(listOf(200, 100, 50)), colors(Framed(0u, 0u, 300u, 300u, 1f)).toSet())
        assertEquals(setOf(listOf(1, 2, 3)), colors(Framed(300u, 0u, 100u, 100u, 3f)).toSet())
        val wide = colors(Framed(0u, 0u, 600u, 200u, 1f), Size(768u, 256u))
        assertEquals(listOf(200, 100, 50), wide[0])
        assertEquals(listOf(1, 2, 3), wide[767])
    }
}
