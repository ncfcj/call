package br.com.callserver.app

import android.Manifest
import android.app.Notification
import android.app.NotificationManager
import android.content.Intent
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.call_mobile.Call
import uniffi.call_mobile.CallPerson
import uniffi.call_mobile.CallPhase

fun inCall(name: String, me: Boolean = false, speaking: Boolean = false) = CallPerson(
    name.lowercase(), name, name.take(2).uppercase(), me, speaking, false, false, false, 100u, 100u,
    screen = false, screenSound = false, camera = false,
)

/** Há pouco mais de um minuto, seja quando for que o teste rode. */
private val room get() = Call(
    "v", "Sala", "Turma", null, CallPhase.LIVE, System.currentTimeMillis() - 65_000,
    listOf(inCall("Eu", me = true), inCall("Ana", speaking = true)), false, false,
)

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class CallTest {
    @get:Rule
    val ui = createAndroidComposeRule<ComponentActivity>()
    private val app = FakeApp()
    private val store by lazy { Store(testVault(), reading = Dispatchers.Unconfined) { _, _ -> app } }

    @Before
    fun allow() = shadowOf(RuntimeEnvironment.getApplication())
        .grantPermissions(Manifest.permission.RECORD_AUDIO)

    private fun start() = ui.setContent { CallUi(store, PhoneLine(ui.activity, app)) }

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

    private fun back() {
        ui.activityRule.scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        ui.waitForIdle()
    }

    /** Abre o grupo e entra na sala. */
    private fun joinRoom() {
        start()
        tap("Grupos")
        tap("Turma")
        // O miolo já tem a chamada quando a tela dela abre.
        app.callNow = room
        store.callChanged()
        tap("Ana, Bruno")
    }

    @Test
    fun `o miolo pode avisar da chamada enquanto ainda abre`() {
        app.callNow = room
        val opening = Store(testVault()) { _, watcher ->
            watcher.callChanged()
            app
        }
        assertEquals("Sala", opening.call.value?.title)
    }

    @Test
    fun `um toque na sala entra, e o voltar deixa a chamada numa faixa`() {
        joinRoom()
        assertEquals(listOf("microfone: true", "entrar em v"), app.did.takeLast(2))
        ui.onNodeWithContentDescription("Ana, falando").assertIsDisplayed()
        ui.onNodeWithText("Turma · 1:0", substring = true).assertIsDisplayed()
        back()
        ui.onNodeWithText("Salas").assertIsDisplayed()
        ui.onNodeWithText("Sala · 1:0", substring = true).performClick()
        ui.waitForIdle()
        ui.onNodeWithContentDescription("Ana, falando").assertIsDisplayed()
        assertTrue("desligar" !in app.did)
    }

    @Test
    fun `os botoes da chamada mandam no miolo, e o fim fecha a tela`() {
        joinRoom()
        tapIcon("Desligar o microfone")
        change { callNow = room.copy(muted = true, deafened = true) }
        tapIcon("Ligar o microfone")
        tapIcon("Voltar a ouvir")
        tapIcon("Sair da chamada")
        assertEquals(listOf("mudo", "mudo", "surdo", "desligar"), app.did.takeLast(4))
        change { callNow = null }
        ui.onNodeWithText("Salas").assertIsDisplayed()
        ui.onAllNodesWithContentDescription("Sair da chamada").assertCountEquals(0)
    }

    @Test
    fun `quem esta ausente aparece como ausente, e nao so como mudo`() {
        joinRoom()
        ui.onAllNodesWithText("Ausente").assertCountEquals(0)
        change { callNow = room.copy(people = listOf(inCall("Ana").copy(muted = true, away = true))) }
        ui.onNodeWithText("Ausente").assertIsDisplayed()
        ui.onNodeWithContentDescription("Ana, ausente, microfone desligado").assertIsDisplayed()
    }

    @Test
    fun `cada pessoa tem o seu volume, menos voce`() {
        joinRoom()
        ui.onNodeWithContentDescription("Ana, falando").performClick()
        ui.onNodeWithText("Volume de Ana").assertIsDisplayed()
        ui.onAllNodesWithText("Transmissão").assertCountEquals(0)
        ui.onNodeWithContentDescription("Volume: Voz")
            .performSemanticsAction(SemanticsActions.SetProgress) { it(150f) }
        ui.waitForIdle()
        assertEquals("volume de ana: 150", app.did.last())
        tap("Voltar a 100%")
        assertEquals("volume de ana: 100", app.did.last())
        tap("Pronto")
        ui.onNodeWithContentDescription("Eu").performClick()
        ui.onAllNodesWithText("Volume de Eu").assertCountEquals(0)
    }

    @Test
    fun `sem conexao a tela diz o que esta acontecendo`() {
        joinRoom()
        for ((phase, text) in listOf(
            CallPhase.JOINING to "Conectando…",
            CallPhase.RECONNECTING to "Reconectando…",
            CallPhase.OFFLINE to "Sem internet. Esperando ela voltar…",
        )) {
            change { callNow = room.copy(phase = phase) }
            ui.onNodeWithText(text).assertIsDisplayed()
        }
        change { callNow = room.copy(phase = CallPhase.HELD) }
        ui.onNodeWithText("Voltar").assertIsDisplayed()
    }

    @Test
    fun `quem liga aparece por cima, e da para atender ou recusar`() {
        joinRoom()
        change { ringingNow = person("Bruno") }
        ui.onNodeWithText("Se atender, você sai de Sala.").assertIsDisplayed()
        back()
        ui.onNodeWithText("Bruno").assertIsDisplayed()
        tapIcon("Recusar")
        assertEquals("recusar", app.did.last())
        tapIcon("Atender")
        assertEquals(listOf("microfone: true", "atender"), app.did.takeLast(2))
        val private = room.copy(title = "Bruno", place = "", person = person("Bruno"))
        change {
            ringingNow = null
            callNow = private
        }
        ui.onNodeWithText("Em chamada · 1:0", substring = true).assertIsDisplayed()
    }

    @Test
    fun `da conversa se liga, e o aviso leva a tela da chamada`() {
        start()
        tap("oi, bora jogar?")
        app.callNow = room.copy(
            title = "Ana", place = "", person = person("Ana"), phase = CallPhase.OUTGOING,
            sinceMs = null, people = emptyList(),
        )
        store.callChanged()
        tapIcon("Ligar para Ana")
        assertEquals("ligar em c-ana", app.did.last { it.startsWith("ligar") })
        ui.onNodeWithText("Chamando…").assertIsDisplayed()
        back()
        store.asked.value = CallAsk.Show
        ui.waitForIdle()
        ui.onNodeWithText("Chamando…").assertIsDisplayed()
        assertNull(store.asked.value)
    }

    @Test
    fun `o aviso de atender atende`() {
        start()
        change { ringingNow = person("Ana") }
        store.asked.value = CallAsk.Answer
        ui.waitForIdle()
        assertEquals("atender", app.did.last())
    }

    @Test
    fun `a limpeza do som se escolhe em Voce`() {
        start()
        tap("Você")
        tap("Tirar o eco pelo Call")
        assertEquals("limpar: true", app.did.last())
    }

    @Test
    fun `o tempo da chamada`() {
        assertEquals("0:00", callTime(-5))
        assertEquals("1:05", callTime(65_999))
        assertEquals("1:02:03", callTime(3_723_000))
    }
}

/** O aviso e o serviço, no app inteiro (com o miolo de verdade, sem conta). */
@RunWith(RobolectricTestRunner::class)
class CallNoticesTest {
    private val application get() = RuntimeEnvironment.getApplication() as CallApplication
    private val shown get() =
        shadowOf(application.getSystemService(NotificationManager::class.java))

    @Test
    fun `quem liga toca ate parar`() {
        application.notices.ring(person("Ana"))
        val notice = shown.getNotification(CallNotices.RINGING_ID)
        assertTrue(notice.flags and Notification.FLAG_INSISTENT != 0)
        assertEquals("Ana", notice.extras.getString(Notification.EXTRA_TITLE))
        application.notices.ring(null)
        assertNull(shown.getNotification(CallNotices.RINGING_ID))
    }

    @Test
    fun `a chamada em andamento tem desligar e mudo`() {
        val live = application.notices.ongoing(room)
        assertTrue(live.extras.getBoolean(Notification.EXTRA_SHOW_CHRONOMETER))
        assertTrue(live.actions.any { it.title == "Silenciar" })
        val muted = application.notices.ongoing(room.copy(muted = true))
        assertTrue(muted.actions.any { it.title == "Ligar o microfone" })
    }

    @Test
    fun `o servico sem chamada mostra o aviso e termina`() {
        val service = Robolectric.buildService(CallService::class.java).create()
        service.get().onStartCommand(Intent(), 0, 1)
        shadowOf(Looper.getMainLooper()).idle()
        assertTrue(shadowOf(service.get()).isStoppedBySelf)
    }
}
