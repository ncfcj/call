package br.com.callserver.app

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import androidx.activity.ComponentActivity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import androidx.core.net.toUri
import java.io.File
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.call_mobile.Card
import uniffi.call_mobile.Friendship
import uniffi.call_mobile.Status

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class ProfileTest {
    @get:Rule
    val ui = createAndroidComposeRule<ComponentActivity>()
    private val app = FakeApp()
    private val store = Store(testVault(), null, Dispatchers.Unconfined) { _, _ -> app }

    private fun start() = ui.setContent { CallUi(store, PhoneLine(ui.activity, app)) }

    private fun change(f: FakeApp.() -> Unit) {
        app.f()
        store.changed()
        store.callChanged()
        ui.waitForIdle()
    }

    private fun tap(text: String) {
        ui.onAllNodesWithText(text).onFirst().performClick()
        ui.waitForIdle()
    }

    private fun shows(text: String) = ui.onNodeWithText(text).performScrollTo().assertIsDisplayed()
    private fun gone(text: String) = ui.onNodeWithText(text).assertDoesNotExist()
    private fun field(label: String) = ui.onNode(hasSetTextAction() and hasText(label))
    private fun type(label: String, text: String) {
        field(label).performTextReplacement(text)
        ui.waitForIdle()
    }

    private fun back() {
        ui.activityRule.scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        ui.waitForIdle()
    }

    private fun openMine() {
        start()
        tap("Você")
        tap("Perfil")
    }

    @Test
    fun `o cartao mostra a pessoa, o perfil e o proximo passo`() {
        app.cardNow = Card(person("Rui"), true, "Dono", Friendship.STRANGER)
        start()
        tap("Grupos")
        tap("Turma")
        ui.onNodeWithContentDescription("Membros").performClick()
        ui.onNodeWithContentDescription("Rui").performClick()
        ui.waitForIdle()
        assertTrue("cartão rui g" in app.did && "perfil rui" in app.did)
        for (text in listOf("Offline", "Dono", "Só na paz", "Celeste", "Hades", "ana_joga")) shows(text)
        shows("No Call desde dezembro de 2026")
        tap("Adicionar amigo")
        assertTrue("pedir rui" in app.did)
        gone("Só na paz")
    }

    @Test
    fun `cada relacao tem as suas acoes`() {
        start()
        fun act(friendship: Friendship, action: String, did: String) {
            app.cardNow = Card(person("Ana", online = true), false, null, friendship)
            ui.onNodeWithContentDescription("Caio").performClick()
            ui.waitForIdle()
            gone("Disponível")
            shows(action).performClick()
            ui.waitForIdle()
            assertEquals(did, app.did.last { !it.startsWith("cartão") })
        }
        act(Friendship.INCOMING, "Aceitar amizade", "aceitar ana")
        // Os da lista de pedidos têm o mesmo nome; no cartão, vale o que está nele.
        act(Friendship.OUTGOING, "Cancelar pedido de amizade", "desistir de ana")
        act(Friendship.FRIEND, "Enviar mensagem", "na tela: c-ana")
    }

    @Test
    fun `a foto na conversa abre o cartao, e o perfil que nao veio diz por que`() {
        start()
        tap("oi, bora jogar?")
        app.profileRefused = "Sem conexão com o Call."
        ui.onAllNodesWithContentDescription("Foto de Ana").onFirst().performClick()
        ui.waitForIdle()
        assertTrue("cartão ana null" in app.did)
        shows("Disponível")
        shows("Sem conexão com o Call.")
        // Alguém liga: a ligação fica na frente.
        change { ringingNow = person("Bruno") }
        gone("Disponível")
        ui.onNodeWithContentDescription("Atender").assertIsDisplayed()
    }

    @Test
    fun `mudar o status`() {
        app.homeNow = app.homeNow.copy(me = app.homeNow.me.copy(status = Status.BUSY))
        start()
        tap("Você")
        tap("Status")
        ui.onNodeWithText("Pode falar com você").assertIsDisplayed()
        ui.onNode(hasText("Ocupado") and hasText("computador", substring = true)).assertIsSelected()
        tap("Invisível")
        assertTrue("status INVISIBLE" in app.did)
        gone("Pode falar com você")
    }

    @Test
    fun `os textos so se salvam quando mudam e cabem`() {
        openMine()
        shows("Salvar").assertIsNotEnabled()
        field("Jogos favoritos").assertExists()
        ui.onNodeWithText("Celeste, Hades").assertExists()
        type("Sobre você", "a".repeat(251))
        shows("O sobre passa de 250 caracteres")
        shows("Salvar").assertIsNotEnabled()
        type("Sobre você", "oi ")
        type("Jogos favoritos", "Celeste, ,Tetris")
        shows("2/250")
        app.refuse = "sem conexão"
        shows("Salvar").assertIsEnabled().performClick()
        ui.waitForIdle()
        shows("Sem conexão")
        app.refuse = null
        shows("Salvar").performClick()
        ui.waitForIdle()
        assertEquals("salvar oi [Celeste, Tetris] ana_joga", app.did.last { "salvar" in it })
        shows("Salvar").assertIsNotEnabled()
        ui.onNodeWithText("Celeste, Tetris").assertExists()
    }

    @Test
    fun `sair com texto nao salvo pergunta antes`() {
        openMine()
        type("Nome na Steam", "outra")
        back()
        ui.onNodeWithText("Sair sem salvar?").assertIsDisplayed()
        tap("Cancelar")
        ui.onNodeWithText("outra").assertExists()
        back()
        tap("Sair sem salvar")
        gone("Seu perfil")
        tap("Perfil")
        ui.onNodeWithText("ana_joga").assertExists()
        back()
        gone("Seu perfil")
    }

    @Test
    fun `escolher, ajustar e tirar o banner sem perder o que foi escrito`() {
        openMine()
        type("Nome na Steam", "outra")
        choose("Escolher banner", picture(900, 900, Color.RED).bytes())
        ui.waitUntil(10_000) { ui.onAllNodesWithText("Usar este banner").fetchSemanticsNodes().isNotEmpty() }
        ui.onNodeWithContentDescription("Aproximar")
            .performSemanticsAction(SemanticsActions.SetProgress) { it(3f) }
        app.refuse = "sem conexão"
        tap("Usar este banner")
        ui.waitUntil(10_000) { ui.onAllNodesWithText("Sem conexão").fetchSemanticsNodes().isNotEmpty() }
        app.refuse = null
        tap("Usar este banner")
        ui.waitUntil(10_000) { ui.onAllNodesWithText("Trocar banner").fetchSemanticsNodes().isNotEmpty() }
        assertEquals(768 * 256 * 3, app.sentPicture.size)
        ui.onNodeWithText("outra").assertExists()
        ui.onNodeWithContentDescription("Remover banner").performClick()
        ui.waitForIdle()
        assertTrue("tirar BANNER" in app.did)
        ui.onNodeWithText("Escolher banner").assertExists()
    }

    @Test
    fun `um arquivo que nao e imagem volta ao perfil`() {
        openMine()
        choose("Escolher foto", "não é imagem".toByteArray())
        ui.waitUntil(10_000) {
            ui.onAllNodesWithText("Não consegui abrir essa imagem.").fetchSemanticsNodes().isNotEmpty()
        }
        ui.onNodeWithText("Seu perfil").assertIsDisplayed()
    }

    /** Toca em [button] e responde como o seletor de fotos do Android. */
    private fun choose(button: String, bytes: ByteArray) {
        val file = File.createTempFile("escolhida", "").apply { writeBytes(bytes) }
        shows(button).performClick()
        ui.waitForIdle()
        ui.activityRule.scenario.onActivity {
            val asked = shadowOf(it).nextStartedActivityForResult.intent
            shadowOf(it).receiveResult(asked, Activity.RESULT_OK, Intent().setData(file.toUri()))
        }
        ui.waitForIdle()
    }

    @Test
    fun `a foto que chega entra no lugar das iniciais`() {
        app.pictureNow = picture(256, 256, Color.RED).bytes()
        app.homeNow = app.homeNow.copy(friends = listOf(person("Bruno").copy(photo = "f1")))
        start()
        ui.waitUntil(10_000) { store.pictures.ready("f1") != null }
        assertEquals(listOf("imagem PHOTO f1"), app.did.filter { "imagem" in it })
        change { homeNow = homeNow.copy(friends = listOf(person("Bruno").copy(photo = "f2"))) }
        ui.waitUntil(10_000) { store.pictures.ready("f2") != null }
    }
}
