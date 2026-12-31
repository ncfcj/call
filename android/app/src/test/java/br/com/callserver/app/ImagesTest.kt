package br.com.callserver.app

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.net.Uri
import android.os.Looper
import android.provider.MediaStore
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.core.net.toUri
import java.io.ByteArrayOutputStream
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.call_mobile.ChatImage
import uniffi.call_mobile.Delivery
import uniffi.call_mobile.uploadSize

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class ImagesTest {
    @get:Rule
    val ui = createAndroidComposeRule<ComponentActivity>()
    private val app = FakeApp()
    private val store = Store(testVault(), null, Dispatchers.Unconfined) { _, _ -> app }
    private val resolver get() = ui.activity.contentResolver
    private val jpeg = picture(80, 60, Color.RED).bytes(Bitmap.CompressFormat.JPEG)

    private fun file(bytes: ByteArray) =
        File.createTempFile("escolhida", "").apply { writeBytes(bytes) }.toUri()

    private fun ref(id: String) = ChatImage(id, 80u, 60u)

    private fun start(change: FakeApp.() -> Unit = {}) {
        app.thumbNow = { jpeg }
        app.imageNow = { jpeg }
        app.change()
        ui.setContent { CallUi(store, PhoneLine(ui.activity, app)) }
        ui.onNodeWithText("oi, bora jogar?").performClick()
        ui.waitForIdle()
    }

    private fun change(f: FakeApp.() -> Unit) {
        app.f()
        store.changed()
        ui.waitForIdle()
    }

    private fun tapIcon(label: String) {
        ui.onNodeWithContentDescription(label).performClick()
        ui.waitForIdle()
    }

    private fun until(ready: () -> Boolean) = ui.waitUntil(10_000) {
        shadowOf(Looper.getMainLooper()).idle()
        ready()
    }

    /** Espera este aviso no pé da tela. */
    private fun says(text: String) = until {
        ui.onAllNodesWithText(text).fetchSemanticsNodes().isNotEmpty()
    }

    /** O seletor de fotos devolve estes arquivos. */
    private fun pick(vararg files: Uri) = ui.activityRule.scenario.onActivity {
        val shadow = shadowOf(it)
        val clip = android.content.ClipData.newRawUri("", files[0])
        files.drop(1).forEach { file -> clip.addItem(android.content.ClipData.Item(file)) }
        val answer = Intent().apply { clipData = clip }
        shadow.receiveResult(shadow.nextStartedActivityForResult.intent, -1, answer)
    }

    @Test
    fun `a imagem escolhida vira um JPEG simples, dentro dos limites`() = runBlocking {
        val big = prepare(resolver, file(picture(5_000, 1_000, Color.RED).bytes()))!!
        assertEquals(uploadSize(5_000u, 1_000u), big.size)
        assertEquals(4_096u, big.size.width)
        val opened = BitmapFactory.decodeByteArray(big.jpeg, 0, big.jpeg.size)
        assertEquals(big.size.height.toInt(), opened.height)
        val thumb = BitmapFactory.decodeByteArray(big.thumb, 0, big.thumb.size)
        assertEquals(640, thumb.width)
        assertEquals("uma passada só", 1, frames(big.jpeg))

        val clear = prepare(resolver, file(picture(20, 10, Color.TRANSPARENT).bytes()))!!
        assertEquals(20u, clear.size.width)
        val white = BitmapFactory.decodeByteArray(clear.jpeg, 0, clear.jpeg.size).getPixel(5, 5)
        assertEquals(Color.WHITE, white)
        assertNull(prepare(resolver, file("não é imagem".toByteArray())))
    }

    /** Quantos quadros há no JPEG; falha se ele não é do tipo simples que o servidor aceita. */
    private fun frames(jpeg: ByteArray): Int {
        fun at(i: Int) = jpeg[i].toInt() and 0xFF
        var (i, frames) = 2 to 0
        while (at(i + 1) != 0xDA) {
            assertEquals(0xFF, at(i))
            val kind = at(i + 1)
            assertTrue("segmento %x".format(kind), kind in listOf(0xC0, 0xC4, 0xDB, 0xFE) + (0xE0..0xEF))
            if (kind == 0xC0) frames += 1
            i += 2 + at(i + 2) * 256 + at(i + 3)
        }
        val marks = (i + 2 until jpeg.size - 1).filter { at(it) == 0xFF && at(it + 1) != 0 }
        assertEquals("nada depois do fim", listOf(jpeg.size - 2), marks)
        return frames
    }

    @Test
    fun `uma imagem pesada demais fica menor, e nao borrada`() = runBlocking {
        val noise = Bitmap.createBitmap(2_900, 2_900, Bitmap.Config.ARGB_8888)
        val random = java.util.Random(1)
        noise.setPixels(IntArray(2_900 * 2_900) { random.nextInt() or (0xFF shl 24) }, 0, 2_900, 0, 0, 2_900, 2_900)
        val ready = prepare(resolver, file(noise.bytes()))!!
        assertTrue("${ready.jpeg.size}", ready.jpeg.size <= 5_242_880)
        assertTrue(ready.size.width < 2_900u && ready.size.width > 1_600u)
    }

    @Test
    fun `cada imagem ocupa o lugar dela, com espaco para o dedo`() {
        assertEquals(4f / 3 to 300f, alone(4_000, 3_000))
        assertEquals(0.5f to 160f, alone(500, 1_000))
        assertEquals("nunca cresce", 1f to 100f, alone(100, 100))
        assertEquals(1f to 48f, alone(8, 8))
        assertEquals("um risco", 4f to 192f, alone(10, 1))
        assertEquals(0.4f to 100f, alone(100, 4_000))
    }

    @Test
    fun `escolher, tirar e enviar so a imagem`() {
        start()
        ui.onNodeWithContentDescription("Enviar").assertIsNotEnabled()
        tapIcon("Enviar imagens")
        pick(file(jpeg), file("quebrada".toByteArray()), file(jpeg))
        until { store.opening.value["c-ana"] == 0 }
        assertEquals(2, app.attached.size)
        assertEquals(listOf(80u, 80u), app.attached.map { it.size.width })
        says("Não consegui abrir essa imagem.")
        // O aviso fica por cima da bandeja enquanto está na tela.
        ui.mainClock.advanceTimeBy(5_000)

        change { chatNow = chatNow!!.copy(attached = listOf(ref("a"), ref("b")), room = 2u) }
        tapIcon("Tirar a imagem 2")
        assertEquals("tirar b de c-ana", app.did.last())
        ui.onNodeWithContentDescription("Enviar").assertIsEnabled().performClick()
        assertEquals("enviar: ", app.did.last())

        store.opening.value = mapOf("c-ana" to 1)
        ui.waitForIdle()
        ui.onNodeWithContentDescription("Abrindo uma imagem").assertIsDisplayed()
        ui.onNodeWithContentDescription("Enviar").assertIsNotEnabled()
        change { chatNow = chatNow!!.copy(room = 0u) }
        tapIcon("Enviar imagens")
        says("Cada mensagem leva até 4 imagens.")
        assertNull(shadowOf(ui.activity).nextStartedActivityForResult)
    }

    @Test
    fun `so entram as que cabem`() {
        val chat = app.chatNow!!.copy(room = 3u)
        store.opening.value = mapOf(chat.channel to 1)
        store.attach(resolver, chat, List(3) { file(jpeg) })
        until { store.opening.value[chat.channel] == 1 }
        assertEquals(2, app.attached.size)
        app.refuse = "sem espaço"
        store.attach(resolver, chat, List(2) { file(jpeg) })
        until { store.opening.value[chat.channel] == 1 }
        assertEquals("a recusa de uma não prende a outra", 2, app.did.takeLast(2).count { it == "anexar em c-ana" })
    }

    @Test
    fun `as imagens da mensagem abrem inteiras e se salvam`() {
        start {
            chatNow = chatNow!!.copy(
                messages = listOf(
                    message(1, "", images = listOf(ref("a"), ref("b"), ref("c"))),
                    message(2, "olha", mine = true, delivery = Delivery.SENDING, images = listOf(ref("d"))),
                ),
            )
        }
        ui.onNode(hasContentDescription(": 3 imagens", substring = true)).assertIsDisplayed()
        ui.onNode(hasContentDescription(": olha, 1 imagem, enviando", substring = true)).assertIsDisplayed()
        tapIcon("Imagem 2 de 3")
        ui.onNodeWithText("Ana (2 de 3)").assertIsDisplayed()
        until { "inteira b" in app.did }
        val saved = ByteArrayOutputStream()
        ui.waitForIdle()
        val images = MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        shadowOf(resolver).registerOutputStream(Uri.withAppendedPath(images, "1"), saved)
        tapIcon("Salvar na galeria")
        says("Imagem salva na galeria.")
        val insert = shadowOf(resolver).insertStatements.single()
        assertEquals("Pictures/Call", insert.contentValues.getAsString("relative_path"))
        tapIcon("Fechar a imagem")
        ui.onNodeWithContentDescription("Imagem 2 de 3").assertIsDisplayed()
        // Numa mensagem só com imagens não há texto para copiar.
        ui.onNode(hasContentDescription(": 3 imagens", substring = true)).performTouchInput { click(topCenter) }
        ui.waitForIdle()
        ui.onNodeWithText("Ver perfil").assertExists()
        ui.onNodeWithText("Copiar").assertDoesNotExist()
    }

    @Test
    fun `a imagem que nao abriu pode tentar de novo`() {
        start {
            chatNow = chatNow!!.copy(messages = listOf(message(1, "", images = listOf(ref("a")))))
            imageNow = { byteArrayOf(1) }
        }
        tapIcon("Imagem")
        says("Não consegui abrir a imagem.")
        ui.onNodeWithContentDescription("Salvar na galeria").assertIsNotEnabled()
        app.imageNow = { jpeg }
        ui.onNodeWithText("Tentar de novo").performClick()
        until {
            ui.onAllNodesWithText("Não consegui abrir a imagem.").fetchSemanticsNodes().isEmpty()
        }
        ui.waitForIdle()
        ui.onNodeWithContentDescription("Salvar na galeria").assertIsEnabled()
        // A mensagem expirou com a imagem aberta.
        change { chatNow = chatNow!!.copy(messages = listOf(message(2))) }
        ui.onNodeWithText("mensagem 2").assertIsDisplayed()
    }

    @Test
    fun `so abre a imagem do tamanho anunciado`() {
        assertNotNull(openWhole(jpeg, ref("a")))
        assertNull(openWhole(jpeg, ChatImage("a", 60u, 80u)))
        assertNull(openWhole(byteArrayOf(1, 2), ref("a")))
        val long = picture(5_000, 4, Color.RED).bytes()
        assertNull("maior que o limite", openWhole(long, ChatImage("a", 5_000u, 4u)))
        assertFalse(store.opening.value.any())
    }
}
