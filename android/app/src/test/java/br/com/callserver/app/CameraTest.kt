package br.com.callserver.app

import android.Manifest
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.IntSize
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.call_mobile.Call
import uniffi.call_mobile.CallPhase

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class CameraTest {
    @get:Rule
    val ui = createAndroidComposeRule<ComponentActivity>()
    private val app = FakeApp()
    private val store by lazy { Store(testVault(), reading = Dispatchers.Unconfined) { _, _ -> app } }

    private fun room(camera: Boolean) = Call(
        "v", "Sala", "Turma", null, CallPhase.LIVE, null,
        listOf(inCall("Eu", me = true).copy(camera = camera), inCall("Ana")), false, false,
    )

    private fun start() {
        app.callNow = room(camera = false)
        ui.setContent { CallUi(store, PhoneLine(ui.activity, app)) }
        store.callChanged()
        store.asked.value = CallAsk.Show
        ui.waitForIdle()
    }

    private fun tapIcon(label: String) {
        ui.onNodeWithContentDescription(label).performClick()
        ui.waitForIdle()
    }

    @Test
    fun `o botao liga e desliga a camera, e voce se ve`() {
        shadowOf(ui.activity.application).grantPermissions(Manifest.permission.CAMERA)
        start()
        tapIcon("Ligar a câmera")
        assertEquals("câmera: true", app.did.last())
        app.callNow = room(camera = true)
        store.callChanged()
        ui.waitForIdle()
        ui.onNodeWithContentDescription("Sua câmera").assertIsDisplayed()
        tapIcon("Desligar a câmera")
        assertEquals("câmera: false", app.did.last())
    }

    @Test
    fun `sem a permissao, pede antes de ligar`() {
        start()
        tapIcon("Ligar a câmera")
        assertEquals(emptyList<String>(), app.did.filter { it.startsWith("câmera") })
    }

    @Test
    fun `a imagem fica em pe com o aparelho virado para qualquer lado`() {
        // O sensor conta para a direita; em pé, 0.
        assertEquals(listOf(0, 270, 180, 90), listOf(0, 90, 180, 270).map { quarterTurn(it, 0) })
        assertEquals("na mesa, fica como estava", 90, quarterTurn(-1, 90))
        // No meio do caminho, também: 50 graus para a esquerda ainda é em pé, 70 já não.
        assertEquals(listOf(0, 90), listOf(310, 290).map { quarterTurn(it, 0) })
        assertEquals(listOf(90, 0), listOf(310, 340).map { quarterTurn(it, 90) })

        val standing = IntSize(1080, 1920)
        assertEquals(standing, upright(standing, 0, false).size)
        assertEquals(IntSize(1920, 1080), upright(standing, 90, false).size)
        assertEquals(standing, upright(standing, 180, false).size)
    }

    @Test
    fun `um aparelho fraco codifica menor, nas mesmas proporcoes`() {
        assertEquals(IntSize(1080, 1920), shrink(IntSize(1080, 1920), 1920))
        assertEquals(IntSize(720, 1280), shrink(IntSize(1080, 1920), 1280))
        assertEquals(IntSize(640, 360), shrink(IntSize(1920, 1080), 640))
        assertEquals(IntSize(640, 480), shrink(IntSize(641, 481), 1920))
        assertEquals(1280, Encoder.below(IntSize(1080, 1920)))
        assertEquals(null, Encoder.below(IntSize(640, 360)))
    }

    @Test
    fun `o quadro-chave leva os parametros uma vez so`() {
        val head = byteArrayOf(0, 0, 0, 1, 0x67, 9)
        val key = byteArrayOf(0, 0, 0, 1, 0x65, 8)
        assertArrayEquals(head + key, withHead(head, key))
        assertArrayEquals(head + key, withHead(head, head + key))
    }
}
