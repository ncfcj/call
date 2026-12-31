package br.com.callserver.app

import android.media.MediaFormat
import android.net.ConnectivityManager
import androidx.activity.ComponentActivity
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.call_mobile.Call
import uniffi.call_mobile.CallPhase
import uniffi.call_mobile.VideoKind

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class VideoTest {
    @get:Rule
    val ui = createAndroidComposeRule<ComponentActivity>()
    private val app = FakeApp()
    private val store by lazy { Store(testVault(), reading = Dispatchers.Unconfined) { _, _ -> app } }

    private val watched = Shown("ana", VideoKind.SCREEN)
    private val room = Call(
        "v", "Sala", "Turma", null, CallPhase.LIVE, null,
        listOf(
            inCall("Eu", me = true),
            inCall("Ana").copy(screen = true, camera = true),
            inCall("Bruno").copy(camera = true),
        ),
        false, false,
    )

    private fun start(mobileData: Boolean = false) {
        val manager = RuntimeEnvironment.getApplication()
            .getSystemService(ConnectivityManager::class.java)
        shadowOf(manager).setDefaultNetworkActive(true)
        @Suppress("DEPRECATION")
        shadowOf(manager).setActiveNetworkInfo(
            org.robolectric.shadows.ShadowNetworkInfo.newInstance(
                null,
                if (mobileData) ConnectivityManager.TYPE_MOBILE else ConnectivityManager.TYPE_WIFI,
                0, true, android.net.NetworkInfo.State.CONNECTED,
            ),
        )
        app.callNow = room
        ui.setContent { CallUi(store, PhoneLine(ui.activity, app)) }
        store.callChanged()
        store.asked.value = CallAsk.Show
        ui.waitForIdle()
    }

    private fun change(f: FakeApp.() -> Unit) {
        app.f()
        store.callChanged()
        ui.waitForIdle()
    }

    private fun tap(text: String) {
        ui.onNodeWithText(text).performClick()
        ui.waitForIdle()
    }

    private fun tapIcon(label: String) {
        ui.onNodeWithContentDescription(label).performClick()
        ui.waitForIdle()
    }

    @Test
    fun `assistir poe a tela em destaque, e ela sai quando a pessoa para`() {
        start()
        assertFalse(store.looking.value)
        tap("Ana está mostrando a tela")
        ui.onNodeWithContentDescription("Tela de Ana").assertIsDisplayed()
        ui.onAllNodesWithText("Ana está mostrando a tela").assertCountEquals(0)
        assertTrue("a janela flutuante vale", store.looking.value)
        tapIcon("Parar de assistir")
        assertNull(store.watching.value)
        assertFalse(store.looking.value)

        tap("Ana está mostrando a tela")
        change { callNow = room.copy(people = listOf(inCall("Eu", me = true), inCall("Ana"))) }
        ui.onAllNodesWithContentDescription("Tela de Ana").assertCountEquals(0)
        assertNull(store.watching.value)
    }

    @Test
    fun `numa queda o destaque espera a pessoa voltar`() {
        start()
        tap("Ana está mostrando a tela")
        change { callNow = room.copy(phase = CallPhase.RECONNECTING, people = emptyList()) }
        assertEquals(watched, store.watching.value)
        change { callNow = room }
        ui.onNodeWithContentDescription("Tela de Ana").assertIsDisplayed()
    }

    @Test
    fun `a camera abre na tela inteira, e o voltar sai dela`() {
        start()
        tapIcon("Câmera de Bruno")
        ui.onNodeWithContentDescription("Sair da tela cheia").assertIsDisplayed()
        ui.onAllNodesWithContentDescription("Sair da chamada").assertCountEquals(0)
        ui.activityRule.scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        ui.waitForIdle()
        ui.onNodeWithContentDescription("Sair da chamada").assertIsDisplayed()
    }

    @Test
    fun `da tela cheia da para parar de assistir sem sair da chamada`() {
        start()
        tap("Ana está mostrando a tela")
        tapIcon("Ver na tela inteira")
        ui.onNodeWithContentDescription("Sair da tela cheia").assertIsDisplayed()
        tapIcon("Parar de assistir")
        assertNull(store.watching.value)
        ui.onNodeWithText("Ana está mostrando a tela").assertIsDisplayed()
        ui.onNodeWithContentDescription("Sair da chamada").assertIsDisplayed()
        assertTrue("desligar" !in app.did)
    }

    @Test
    @Config(qualifiers = "w824dp-h384dp-land")
    fun `com o celular deitado o destaque nao aperta os botoes`() {
        start()
        tap("Ana está mostrando a tela")
        ui.onNodeWithContentDescription("Parar de assistir").assertIsDisplayed()
        ui.onNodeWithContentDescription("Sair da chamada").assertIsDisplayed()
            .assertHeightIsEqualTo(64.dp)
    }

    @Test
    fun `a transmissao tem o volume dela, separado do da voz`() {
        start()
        tap("Ana está mostrando a tela")
        tapIcon("Ajustar o volume")
        ui.onNodeWithText("A transmissão está sem som.").assertIsDisplayed()
        change { callNow = room.copy(people = room.people.map { it.copy(screenSound = it.screen) }) }
        ui.onAllNodesWithText("A transmissão está sem som.").assertCountEquals(0)
        ui.onNodeWithContentDescription("Volume: Transmissão")
            .performSemanticsAction(SemanticsActions.SetProgress) { it(30f) }
        ui.waitForIdle()
        assertEquals("volume da tela de ana: 30", app.did.last())
        tap("Voltar a 100%")
        assertEquals(
            listOf("volume de ana: 100", "volume da tela de ana: 100"), app.did.takeLast(2),
        )
    }

    @Test
    fun `na tela cheia os botoes esperam o menu do volume fechar`() {
        start()
        tap("Ana está mostrando a tela")
        tapIcon("Ver na tela inteira")
        tapIcon("Ajustar o volume")
        ui.mainClock.advanceTimeBy(5_000)
        ui.onNodeWithText("Volume de Ana").assertIsDisplayed()
        ui.activityRule.scenario.onActivity { store.watching.value = null }
        ui.waitForIdle()
        ui.onAllNodesWithText("Volume de Ana").assertCountEquals(0)
    }

    @Test
    fun `na janela flutuante so ha a imagem`() {
        start()
        tap("Ana está mostrando a tela")
        store.floating.value = true
        ui.waitForIdle()
        ui.onAllNodesWithContentDescription("Sair da chamada").assertCountEquals(0)
        ui.onAllNodesWithContentDescription("Sair da tela cheia").assertCountEquals(0)
        store.floating.value = false
        ui.waitForIdle()
        ui.onNodeWithContentDescription("Sair da chamada").assertIsDisplayed()
    }

    @Test
    fun `nos dados moveis pergunta antes, e lembra da resposta`() {
        start(mobileData = true)
        tap("Ana está mostrando a tela")
        tap("Agora não")
        assertNull(store.watching.value)
        tap("Ana está mostrando a tela")
        tap("Ver nesta chamada")
        assertEquals(watched, store.watching.value)
        assertFalse(app.mobileVideo)
        // Vale até o fim da chamada.
        change { callNow = null }
        change { callNow = room }
        store.asked.value = CallAsk.Show
        ui.waitForIdle()
        tap("Ana está mostrando a tela")
        tap("Sempre ver")
        assertEquals(watched, store.watching.value)
        assertTrue(app.mobileVideo)
    }

    @Test
    fun `a pinca aumenta em volta do dedo sem passar da borda`() {
        val (picture, screen) = Size(1600f, 900f) to Size(1600f, 1000f)
        val at = Offset(400f, 0f)
        val twice = Zoom().change(2f, at, Offset.Zero, picture, screen)
        assertEquals(Zoom(2f, Offset(-400f, 0f)), twice)
        val far = twice.change(1f, at, Offset(-5000f, 5000f), picture, screen)
        assertEquals(Offset(-800f, 400f), far.offset)
        val whole = far.change(0.1f, at, Offset.Zero, picture, screen)
        assertEquals(1f, whole.scale)
        assertEquals(0f, whole.offset.getDistance())
        assertEquals(6f, twice.change(9f, at, Offset.Zero, picture, screen).scale)
    }

    @Test
    fun `a imagem cabe inteira, deitada ou em pe`() {
        val screen = Size(1000f, 1000f)
        assertEquals(Size(1000f, 500f), fit(IntSize(200, 100), screen))
        assertEquals(Size(500f, 1000f), fit(IntSize(100, 200), screen))
        assertEquals(screen, fit(null, screen))
    }

    @Test
    fun `o tamanho da imagem e o recorte do decodificador`() {
        val format = MediaFormat.createVideoFormat("video/avc", 1920, 1088)
        assertEquals(IntSize(1920, 1088), format.pictureSize())
        mapOf("crop-left" to 0, "crop-right" to 1919, "crop-top" to 0, "crop-bottom" to 1079)
            .forEach(format::setInteger)
        assertEquals(IntSize(1920, 1080), format.pictureSize())
    }
}
