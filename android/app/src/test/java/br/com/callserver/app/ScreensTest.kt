package br.com.callserver.app

import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.lifecycle.Lifecycle
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.call_mobile.CallApp
import uniffi.call_mobile.ChatMessage
import uniffi.call_mobile.Connection
import uniffi.call_mobile.Delivery
import uniffi.call_mobile.Stage

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class ScreensTest {
    @get:Rule
    val ui = createAndroidComposeRule<ComponentActivity>()
    private val app = FakeApp()
    private var updater: Updater? = null
    private val store by lazy { Store(testVault(), updater, Dispatchers.Unconfined) { _, _ -> app } }

    private fun start() = ui.setContent { CallUi(store, PhoneLine(ui.activity, app)) }

    private fun change(f: FakeApp.() -> Unit) {
        app.f()
        store.changed()
        ui.waitForIdle()
    }

    private fun field(label: String) = ui.onNode(hasSetTextAction() and hasText(label))
    private fun tap(text: String) {
        ui.onNodeWithText(text).performClick()
        ui.waitForIdle()
    }

    private fun tapIcon(label: String) {
        ui.onNodeWithContentDescription(label).performClick()
        ui.waitForIdle()
    }

    /** Espera algo que vem de outra thread e volta pela da tela. */
    private fun until(ready: () -> Boolean) = ui.waitUntil(10_000) {
        shadowOf(Looper.getMainLooper()).idle()
        ready()
    }

    private fun back() {
        ui.activityRule.scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        ui.waitForIdle()
    }

    @Test
    fun `entrar manda o login e mostra a recusa sem perder o que foi digitado`() {
        app.stageNow = Stage.ENTRANCE
        app.refuse = "login ou senha incorretos"
        start()
        ui.onAllNodesWithText("Entrar")[1].assertIsNotEnabled()
        field("Login ou e-mail").performTextInput("nilo")
        field("Senha").performTextInput("segredo123")
        ui.onAllNodesWithText("Entrar")[1].performClick()
        ui.onNodeWithText("Login ou senha incorretos").assertIsDisplayed()
        assertEquals(listOf("entrar nilo segredo123"), app.did)
        ui.onNodeWithText("nilo").assertIsDisplayed()
    }

    @Test
    fun `a versao nova aparece com as novidades e se instala com um toque`() {
        val installer = FakeInstaller()
        FakeReleases().use { releases ->
            releases.publish(6)
            val dir = ui.activity.cacheDir
            updater = Updater(releases.url("/android.json"), 5, dir, installer)
            start()
            tap("Você")
            tap("Procurar")
            until { updater?.state?.value is Update.Available }
            ui.onNodeWithText("há uma mais nova", substring = true).assertIsDisplayed()
            tap("Ver")
            ui.onNodeWithText("• dois").assertIsDisplayed()
            tap("Atualizar")
            until { installer.installed.isNotEmpty() }
            assertEquals(listOf("apk 6"), installer.installed)
            ui.onNodeWithText("Instalando", substring = true).assertIsDisplayed()
        }
    }

    @Test
    fun `quem esta fora da conta tambem ve a versao nova`() {
        app.stageNow = Stage.ENTRANCE
        FakeReleases().use { releases ->
            releases.publish(6)
            val dir = ui.activity.cacheDir
            val ready = Updater(releases.url("/android.json"), 5, dir, FakeInstaller(false))
            updater = ready
            start()
            ready.front()
            until { ready.state.value is Update.Available }
            tap("Ver")
            tap("Atualizar")
            ui.onNodeWithText("Permitir desta fonte", substring = true).assertIsDisplayed()
            tap("Agora não")
            tap("Ver")
        }
    }

    @Test
    fun `cadastrar pede os quatro campos`() {
        app.stageNow = Stage.ENTRANCE
        start()
        tap("Criar conta")
        field("Login").performTextInput("nilo")
        field("Nome de usuário").performTextInput("nilo.x")
        field("E-mail").performTextInput("nilo@exemplo.com")
        field("Senha").performTextInput("segredo123")
        ui.onAllNodesWithText("Criar conta")[1].performClick()
        ui.waitForIdle()
        assertEquals(listOf("cadastrar nilo nilo.x nilo@exemplo.com segredo123"), app.did)
    }

    @Test
    fun `o codigo se manda sozinho no ultimo numero, e um errado sai do campo`() {
        app.stageNow = Stage.ENTRANCE
        app.codeNow = code()
        start()
        field("Login ou e-mail").performTextInput("nilo")
        field("Senha").performTextInput("segredo123")
        ui.onAllNodesWithText("Entrar")[1].performClick()
        ui.onNodeWithText("ni***@ex***.com", substring = true).assertIsDisplayed()
        ui.onNodeWithText("Mandar outro código em", substring = true).assertIsNotEnabled()
        app.did.clear()
        field("Código").performTextInput("12345")
        assertEquals(emptyList<String>(), app.did)
        app.refuse = "código errado"
        field("Código").performTextInput("6")
        ui.waitForIdle()
        assertEquals(listOf("código d 123456"), app.did)
        ui.onNodeWithText("Código errado").assertIsDisplayed()
        field("Código").assertIsFocused()
        app.refuse = null
        field("Código").performTextInput("654321")
        ui.waitForIdle()
        assertEquals("código d 654321", app.did.last())
        back()
        ui.onNodeWithText("nilo").assertIsDisplayed()
    }

    @Test
    fun `outro codigo so depois da espera`() {
        app.stageNow = Stage.ENTRANCE
        app.codeNow = code(wait = 0u)
        start()
        field("Login ou e-mail").performTextInput("nilo")
        field("Senha").performTextInput("segredo123")
        ui.onAllNodesWithText("Entrar")[1].performClick()
        ui.waitForIdle()
        tap("Mandar outro código")
        ui.waitForIdle()
        assertEquals("outro código d", app.did.last())
    }

    @Test
    fun `a senha esquecida se troca com o codigo e a senha nova`() {
        app.stageNow = Stage.ENTRANCE
        start()
        tap("Esqueci a senha")
        field("Login ou e-mail").performTextInput("nilo")
        tap("Mandar o código")
        ui.onNodeWithText("Se a conta existir", substring = true).assertIsDisplayed()
        field("Código").performTextInput("12345678")
        field("Senha nova").performTextInput("segredo456")
        tap("Trocar a senha e entrar")
        ui.waitForIdle()
        assertEquals(listOf("esqueci nilo", "senha esquecida d 12345678 segredo456"), app.did)
    }

    @Test
    fun `sem e-mail na conta, o app pede um antes de abrir`() {
        app.stageNow = Stage.EMAIL
        start()
        field("E-mail").performTextInput("nilo@exemplo.com")
        tap("Mandar o código")
        field("Código").performTextInput("123456")
        ui.waitForIdle()
        assertEquals(
            listOf("trocar e-mail nilo@exemplo.com ", "confirmar e-mail d 123456"), app.did,
        )
        tap("Corrigir o e-mail")
        tap("Sair da conta")
        ui.waitForIdle()
        assertEquals("sair", app.did.last())
    }

    @Test
    fun `na conta se troca o e-mail e a senha, e se encerram os outros aparelhos`() {
        start()
        tap("Você")
        tap("Conta")
        ui.onNodeWithText("Este aparelho").assertIsDisplayed()
        ui.onNodeWithText("Usado há 3 dias").assertIsDisplayed()
        ui.onAllNodesWithText("Encerrar")[0].performClick()
        tap("Encerrar todos os outros")
        ui.waitForIdle()
        assertEquals(listOf("encerrar s2", "encerrar os outros"), app.did.takeLast(2))

        tap("Senha")
        field("Senha atual").performTextInput("segredo123")
        field("Senha nova").performTextInput("segredo456")
        ui.onNode(hasText("Trocar a senha") and hasClickAction()).performClick()
        ui.waitForIdle()
        assertEquals("trocar senha segredo123 segredo456", app.did.last())

        tap("E-mail")
        field("E-mail").performTextInput("novo@exemplo.com")
        field("Senha atual").performTextInput("segredo456")
        tap("Mandar o código")
        field("Código").performTextInput("123456")
        ui.waitForIdle()
        assertEquals("confirmar e-mail d 123456", app.did.last())
        ui.onNodeWithText("Aparelhos com a conta aberta").assertIsDisplayed()
    }

    @Test
    fun `na conta se trocam o nome, o arroba e o login`() {
        start()
        tap("Você")
        tap("Conta")
        ui.onNodeWithText("en***, só você vê").assertIsDisplayed()

        tap("Nome exibido")
        field("Nome exibido").assertTextContains(app.homeNow!!.me.name)
        field("Nome exibido").performTextReplacement("Nilo Costa")
        tap("Salvar")
        assertEquals("trocar nome Nilo Costa", app.did.last())

        tap("Nome de usuário")
        field("Nome de usuário novo").performTextInput("nilo.c")
        field("Senha atual").performTextInput("segredo123")
        app.refuse = "esse nome de usuário já está em uso"
        tap("Salvar")
        ui.onNodeWithText("Esse nome de usuário já está em uso").assertIsDisplayed()
        app.refuse = null
        tap("Salvar")
        assertEquals("trocar @ nilo.c segredo123", app.did.last())

        tap("Login")
        field("Login novo").performTextInput("outro")
        field("Senha atual").performTextInput("segredo123")
        tap("Salvar")
        assertEquals("trocar login outro segredo123", app.did.last())
        ui.onNodeWithText("Aparelhos com a conta aberta").assertExists()
    }

    @Test
    fun `a conversa abre, conta como lida so na tela, e o voltar fecha`() {
        start()
        tap("oi, bora jogar?")
        ui.onNodeWithContentDescription("mensagem 2", substring = true).assertIsDisplayed()
        assertEquals("na tela: c-ana", app.did.last())
        ui.activityRule.scenario.moveToState(Lifecycle.State.STARTED)
        assertEquals("na tela: null", app.did.last())
        ui.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        assertEquals("na tela: c-ana", app.did.last())
        back()
        assertEquals("na tela: null", app.did.last())
        ui.onNodeWithText("Pedidos de amizade (1)").assertIsDisplayed()
    }

    @Test
    fun `enviar limpa a caixa, e uma recusa a deixa como estava`() {
        start()
        tap("oi, bora jogar?")
        tapIcon("Enviar")
        field("Mensagem").performTextInput("bora")
        app.refuse = "mensagem longa demais"
        // O rascunho também passa pelo miolo; a recusa aqui é só do envio.
        tapIcon("Enviar")
        ui.onNodeWithText("Mensagem longa demais").assertIsDisplayed()
        ui.onNodeWithText("bora").assertIsDisplayed()
        app.refuse = null
        tapIcon("Enviar")
        ui.onAllNodesWithText("bora").assertCountEquals(0)
        assertEquals(listOf("rascunho: bora", "enviar: bora", "enviar: bora"), app.did.drop(1))
    }

    @Test
    fun `o rascunho volta na caixa e o bloqueio a esconde`() {
        app.chatNow = app.chatNow!!.copy(draft = "pela metade")
        start()
        tap("oi, bora jogar?")
        ui.onNodeWithText("pela metade").assertIsDisplayed()
        change { chatNow = chatNow!!.copy(blocked = "Vocês não são mais amigos.") }
        ui.onNodeWithText("Vocês não são mais amigos.").assertIsDisplayed()
        ui.onAllNodesWithText("pela metade").assertCountEquals(0)
    }

    @Test
    fun `a que falhou pode ser tentada de novo ou apagada`() {
        app.chatNow = app.chatNow!!.copy(
            messages = listOf(message(1), message(2, mine = true, delivery = Delivery.FAILED)),
        )
        start()
        tap("oi, bora jogar?")
        tap("Tentar de novo")
        tap("Apagar")
        assertEquals(listOf("reenviar m2", "apagar m2"), app.did.takeLast(2))
    }

    @Test
    fun `cada pagina anterior e pedida uma vez so`() {
        app.chatNow = app.chatNow!!.copy(hasOlder = true)
        start()
        tap("oi, bora jogar?")
        fun asked(times: Int) = ui.waitUntil(5_000) {
            app.did.count { it == "anteriores" } == times
        }
        asked(1)
        change { chatNow = chatNow!!.copy(messages = listOf(message(0)) + chatNow!!.messages) }
        asked(2)
        // Uma que falha espera a pessoa pedir.
        app.refuse = "sem rede"
        change { chatNow = chatNow!!.copy(messages = listOf(message(-1)) + chatNow!!.messages) }
        asked(3)
        app.refuse = null
        tap("Não deu para buscar as anteriores. Tentar de novo")
        asked(4)
    }

    private fun tapMessage(text: String) = tapIcon("Ana, ", text)

    /** A linha de uma mensagem, pelo que o leitor de tela diz dela. */
    private fun tapIcon(author: String, text: String) {
        ui.onNode(hasContentDescription(author, true) and hasContentDescription(text, true))
            .performClick()
        ui.waitForIdle()
    }

    private fun openChat(vararg messages: ChatMessage) {
        app.chatNow = app.chatNow!!.copy(messages = messages.toList())
        start()
        tap("oi, bora jogar?")
    }

    @Test
    fun `so a propria mensagem mostra editar e apagar, conforme o que pode`() {
        openChat(
            message(1, "da ana"),
            message(2, "minha", mine = true, edited = true),
            message(3, "só apagar", mine = true, canEdit = false),
            message(4, "nada", mine = true, canEdit = false, canDelete = false),
        )
        fun actions() = listOf("Copiar", "Editar", "Apagar")
            .filter { ui.onAllNodesWithText(it).fetchSemanticsNodes().isNotEmpty() }
        tapMessage("da ana")
        assertEquals(listOf("Copiar"), actions())
        tapIcon("Eu, ", "minha, editada")
        assertEquals(listOf("Copiar", "Editar", "Apagar"), actions())
        tapIcon("Eu, ", "só apagar")
        assertEquals(listOf("Copiar", "Apagar"), actions())
        tapIcon("Eu, ", "nada")
        assertEquals(listOf("Copiar"), actions())
    }

    @Test
    fun `editar usa a caixa de texto e devolve o rascunho`() {
        openChat(message(1), message(2, "bom dai", mine = true))
        field("Mensagem").performTextInput("pela metade")
        tapIcon("Eu, ", "bom dai")
        tap("Editar")
        ui.onNodeWithText("Editando a mensagem").assertIsDisplayed()
        val box = ui.onNode(hasSetTextAction())
        box.assertIsFocused()
        box.performTextReplacement("bom dia")
        // Recusada, o texto fica na caixa.
        app.refuse = "sem conexão"
        tapIcon("Salvar")
        ui.onNodeWithText("Sem conexão").assertIsDisplayed()
        ui.onNode(hasSetTextAction()).assertTextContains("bom dia")
        app.refuse = null
        tapIcon("Salvar")
        assertEquals("editar m2: bom dia", app.did.last())
        ui.onNode(hasSetTextAction()).assertTextContains("pela metade")
    }

    @Test
    fun `cancelar, salvar sem mudar e o voltar saem da edicao sem mandar nada`() {
        openChat(message(1), message(2, "oi", mine = true))
        val before = app.did.size
        val leave = listOf({ tapIcon("Cancelar a edição") }, { tapIcon("Salvar") }, { back() })
        for (out in leave) {
            tapIcon("Eu, ", "oi")
            tap("Editar")
            out()
            ui.onAllNodesWithText("Editando a mensagem").assertCountEquals(0)
        }
        assertEquals(before, app.did.size)
        // Vazia, só com imagem.
        tapIcon("Eu, ", "oi")
        tap("Editar")
        ui.onNode(hasSetTextAction()).performTextReplacement(" ")
        ui.onNodeWithContentDescription("Salvar").assertIsNotEnabled()
        // Apagada no computador, a edição não tem mais o que mudar.
        change { chatNow = chatNow!!.copy(messages = listOf(message(1))) }
        ui.onAllNodesWithText("Editando a mensagem").assertCountEquals(0)
    }

    @Test
    fun `apagar pergunta antes e mostra a recusa`() {
        openChat(message(1), message(2, "ops", mine = true))
        tapIcon("Eu, ", "ops")
        tap("Apagar")
        ui.onNodeWithText("Ela some para todos", substring = true).assertIsDisplayed()
        tap("Cancelar")
        assertFalse(app.did.any { it.startsWith("apagar") })
        tap("Apagar")
        app.refuse = "Sem conexão"
        ui.onAllNodesWithText("Apagar").onLast().performClick()
        ui.waitForIdle()
        assertEquals("apagar m2 de c-ana", app.did.last())
        ui.onNodeWithText("Sem conexão").assertIsDisplayed()
        app.refuse = null // a tela avisa ao fechar, e esse aviso não é recusado
    }

    @Test
    fun `quem esta no fim ve a mensagem nova`() {
        app.chatNow = app.chatNow!!.copy(messages = (1..60).map { message(it) })
        start()
        tap("oi, bora jogar?")
        change { chatNow = chatNow!!.copy(messages = chatNow!!.messages + message(61)) }
        ui.waitUntil(5_000) {
            ui.onAllNodes(hasContentDescription("mensagem 61", substring = true))
                .fetchSemanticsNodes().isNotEmpty()
        }
        ui.onNodeWithContentDescription("mensagem 61", substring = true).assertIsDisplayed()
    }

    @Test
    fun `pedidos e amigos se resolvem na propria lista`() {
        start()
        tapIcon("Aceitar Caio")
        tapIcon("Recusar Caio")
        tapIcon("Cancelar o pedido para Duda")
        tapIcon("Mais ações para Bruno")
        tap("Desfazer amizade")
        ui.waitForIdle()
        assertFalse("desfazer bruno" in app.did)
        tap("Desfazer amizade")
        ui.waitForIdle()
        assertEquals(
            listOf("aceitar caio", "desistir de caio", "desistir de duda", "desfazer bruno"),
            app.did,
        )
    }

    @Test
    fun `adicionar amigo mostra o erro no proprio campo`() {
        start()
        tapIcon("Adicionar amigo")
        app.refuse = "não existe ninguém com esse nome"
        field("Nome de usuário").performTextInput("@ninguem")
        tap("Enviar pedido")
        ui.onNodeWithText("Não existe ninguém com esse nome").assertIsDisplayed()
        app.refuse = null
        tap("Enviar pedido")
        ui.onNodeWithText("Pedido enviado.").assertIsDisplayed()
        ui.onAllNodesWithText("Enviar pedido").assertCountEquals(0)
    }

    @Test
    fun `um convite leva direto aos canais, e o voltar vai para a lista`() {
        start()
        tap("Grupos")
        tapIcon("Entrar com um convite")
        field("Código do convite").performTextInput(" abc ")
        tap("Entrar")
        assertTrue("convite abc" in app.did)
        ui.onNodeWithText("Salas").assertIsDisplayed()
        back()
        ui.onNodeWithText("Turma").assertIsDisplayed()
        ui.onAllNodesWithText("Salas").assertCountEquals(0)
    }

    @Test
    fun `um grupo abre as salas, os canais, os membros e a saida`() {
        start()
        tap("Grupos")
        tap("Turma")
        ui.onNodeWithText("Ana, Bruno").assertIsDisplayed()
        tapIcon("Membros")
        ui.waitForIdle()
        assertEquals("membros de g", app.did.last())
        tapIcon("Adicionar Rui como amigo")
        ui.waitForIdle()
        assertEquals("pedir rui", app.did.last())
        back()
        tapIcon("Mais ações do grupo")
        tap("Sair do grupo")
        tap("Sair do grupo")
        ui.waitForIdle()
        assertEquals("sair de g", app.did.last())
        ui.onNodeWithContentDescription("Entrar com um convite").assertIsDisplayed()
    }

    @Test
    fun `um grupo que sumiu avisa em vez de travar`() {
        start()
        tap("Grupos")
        tap("Turma")
        change { guildNow = null }
        ui.waitUntil(5_000) {
            ui.onAllNodesWithText("Voltar").fetchSemanticsNodes().isNotEmpty()
        }
        tap("Voltar")
        ui.onNodeWithText("Turma").assertIsDisplayed()
    }

    @Test
    fun `sem conexao aparece a faixa, com o tentar ja`() {
        app.homeNow = app.homeNow.copy(connection = Connection.Waiting(4u))
        start()
        tap("Tentar já")
        assertTrue("rede" in app.did)
    }

    @Test
    fun `sair da conta confirma antes`() {
        start()
        tap("Você")
        tap("Sair da conta")
        assertFalse("sair" in app.did)
        tap("Sair")
        ui.waitForIdle()
        assertTrue("sair" in app.did)
    }

    /** O miolo de verdade, na biblioteca do PC: prova que ela carrega e conversa com o Kotlin. */
    @Test
    fun `sem servidor, o miolo de verdade explica o que houve`() {
        val dir = kotlin.io.path.createTempDirectory().toFile()
        val real = Store(testVault()) { session, watcher ->
            CallApp("http://127.0.0.1:1", dir.path, "Celular", session, watcher)
        }
        ui.setContent { CallUi(real, PhoneLine(ui.activity, real.app)) }
        field("Login ou e-mail").performTextInput("nilo")
        field("Senha").performTextInput("segredo123")
        ui.onAllNodesWithText("Entrar")[1].performClick()
        ui.waitUntil(20_000) {
            ui.onAllNodes(hasText("Sem conexão com o Call", substring = true))
                .fetchSemanticsNodes().isNotEmpty()
        }
    }
}
