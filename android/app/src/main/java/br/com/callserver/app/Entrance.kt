package br.com.callserver.app

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import uniffi.call_mobile.CallAppInterface

/** O que a tela de fora da conta faz. */
private enum class Entering(val title: String, val action: String) {
    Login("Entrar", "Entrar"),
    Register("Criar conta", "Criar conta"),
    Forgot("Esqueci a senha", "Mandar o código"),
}

/** Entrar, criar a conta ou trocar a senha esquecida. */
@Composable
fun EntranceScreen(store: Store) {
    var step by rememberSaveable { mutableStateOf(Entering.Login) }
    var login by rememberSaveable { mutableStateOf("") }
    var username by rememberSaveable { mutableStateOf("") }
    var name by rememberSaveable { mutableStateOf("") }
    var email by rememberSaveable { mutableStateOf("") }
    // Fora do estado salvo: o Android o grava em disco.
    var password by remember { mutableStateOf("") }
    // Ler o código noutro app pode fechar este: o pedido fica guardado, e a tela volta nele.
    var sent by rememberSaveable(stateSaver = SentCode.Saver) { mutableStateOf<SentCode?>(null) }
    val asking = rememberAsking()

    fun go(next: Entering) {
        step = next
        password = ""
        asking.error = null
    }

    val code = sent
    if (code != null) {
        BackHandler(!asking.busy) { sent = null }
        CodeScreen(
            store, asking, code,
            title = when (step) {
                Entering.Login -> "Digite o código"
                Entering.Register -> "Confirme seu e-mail"
                Entering.Forgot -> "Troque a senha"
            },
            action = when (step) {
                Entering.Login -> "Entrar"
                Entering.Register -> "Criar conta"
                Entering.Forgot -> "Trocar a senha e entrar"
            },
            back = if (step == Entering.Register) "Corrigir o e-mail" else "Voltar",
            onBack = { sent = null },
            newPassword = step == Entering.Forgot,
            onSent = { sent = it },
        ) { typed, new ->
            // Deu certo: esta tela sai sozinha, quando o miolo avisar.
            if (new != null) resetPassword(code.challenge, typed, new)
            else verify(code.challenge, typed)
        }
        return
    }

    val register = step == Entering.Register
    val ready = login.isNotBlank() && (password.isNotEmpty() || step == Entering.Forgot) &&
        (!register || username.isNotBlank() && name.isNotBlank() && email.isNotBlank())
    fun submit() {
        if (!ready) return
        asking.ask(store) {
            val request = when (step) {
                Entering.Login -> login(login, password)
                Entering.Register -> register(login, username, name, email, password)
                Entering.Forgot -> forgotPassword(login)
            }
            sent = request?.let(::SentCode)
        }
    }

    BackHandler(step == Entering.Forgot && !asking.busy) { go(Entering.Login) }
    EntrancePage {
        Text("Call", style = MaterialTheme.typography.titleLarge)
        if (step == Entering.Forgot) {
            Heading(step.title)
            Text("Mandamos um código para o e-mail da sua conta.", color = Colors.muted)
        } else {
            Heading("A sala está aberta.", MaterialTheme.typography.displaySmall)
            Text(
                "Voz, tela e conversa com a sua turma, sem precisar ligar para ninguém.",
                Modifier.padding(bottom = 12.dp),
                color = Colors.muted,
            )
            PrimaryTabRow(step.ordinal, containerColor = Colors.background) {
                for (tab in listOf(Entering.Login, Entering.Register)) {
                    Tab(
                        step == tab,
                        { go(tab) },
                        enabled = !asking.busy,
                        text = { Text(tab.title) },
                        unselectedContentColor = Colors.muted,
                    )
                }
            }
        }
        Field(
            if (register) "Login" else "Login ou e-mail", login, { login = it }, !asking.busy,
            type = if (register) ContentType.NewUsername else ContentType.Username,
            hint = "Só você sabe o login. Os outros veem o nome de usuário.".takeIf { register },
            onDone = if (step == Entering.Forgot) ::submit else null,
        )
        if (register) {
            Field(
                "Nome de usuário", username, { username = it }, !asking.busy,
                hint = "O @ que os outros veem: letras minúsculas, números, _ e ponto.",
            )
            Field(
                "Nome de exibição", name, { name = it }, !asking.busy,
                capitalization = KeyboardCapitalization.Words,
            )
            EmailField(email, { email = it }, !asking.busy, "Você confirma com um código. Só você o vê.")
        }
        if (step != Entering.Forgot) {
            Password("Senha", password, { password = it }, !asking.busy, register, ::submit)
        }
        ErrorText(asking.error)
        SubmitButton(step.action, asking, ready, ::submit)
        when (step) {
            Entering.Login -> CenterLink("Esqueci a senha", !asking.busy) { go(Entering.Forgot) }
            Entering.Forgot -> CenterLink("Voltar", !asking.busy) { go(Entering.Login) }
            Entering.Register -> {}
        }
    }
}

/** A conta já está aberta, mas é de antes do e-mail: sem ele, o app não segue. */
@Composable
fun EmailScreen(store: Store) {
    var email by rememberSaveable { mutableStateOf("") }
    var sent by rememberSaveable(stateSaver = SentCode.Saver) { mutableStateOf<SentCode?>(null) }
    val asking = rememberAsking()
    val code = sent
    if (code != null) {
        BackHandler(!asking.busy) { sent = null }
        CodeScreen(
            store, asking, code, "Confirme seu e-mail", "Confirmar", "Corrigir o e-mail",
            onBack = { sent = null },
            onSent = { sent = it },
        ) { typed, _ -> verifyEmail(code.challenge, typed) }
        return
    }
    fun submit() {
        if (email.isBlank()) return
        asking.ask(store) { sent = SentCode(changeEmail(email, "")) }
    }
    EntrancePage {
        Heading("Adicione seu e-mail")
        Text(
            "Ele protege a sua conta: ao entrar, você confirma um código que vai para ele, e é " +
                "por ele que se troca uma senha esquecida. Ninguém mais o vê.",
            color = Colors.muted,
        )
        EmailField(email, { email = it }, !asking.busy, onDone = ::submit)
        ErrorText(asking.error)
        SubmitButton("Mandar o código", asking, email.isNotBlank(), ::submit)
        CenterLink("Sair da conta", !asking.busy) { store.act { logout() } }
    }
}

@Composable
private fun CodeScreen(
    store: Store,
    asking: Asking,
    sent: SentCode,
    title: String,
    action: String,
    back: String,
    onBack: () -> Unit,
    onSent: (SentCode) -> Unit,
    newPassword: Boolean = false,
    onCode: suspend CallAppInterface.(code: String, password: String?) -> Unit,
) = EntrancePage {
    Heading(title)
    CodeForm(store, asking, sent, action, onSent, newPassword, onCode)
    CenterLink(back, !asking.busy) {
        asking.error = null
        onBack()
    }
}

/** A coluna que rola, com a largura de um formulário também num aparelho largo. */
@Composable
private fun EntrancePage(content: @Composable ColumnScope.() -> Unit) = Column(
    Modifier.fillMaxSize().safeDrawingPadding().verticalScroll(rememberScrollState())
        .padding(24.dp),
    horizontalAlignment = Alignment.CenterHorizontally,
) {
    Column(Modifier.widthIn(max = 420.dp), Arrangement.spacedBy(12.dp), content = content)
}

@Composable
private fun Heading(
    text: String,
    style: TextStyle = MaterialTheme.typography.headlineMedium,
) = Text(text, Modifier.padding(top = 24.dp).semantics { heading() }, style = style)

@Composable
private fun CenterLink(label: String, enabled: Boolean, onClick: () -> Unit) =
    TextButton(onClick, Modifier.fillMaxWidth(), enabled) { Text(label) }

/** Há uma conta, mas nada dela no celular ainda: só acontece na primeira abertura sem rede. */
@Composable
fun OpeningScreen(store: Store) {
    var slow by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) {
        delay(5_000)
        slow = true
    }
    Box(Modifier.fillMaxSize().safeDrawingPadding(), Alignment.Center) {
        Column(
            Modifier.padding(32.dp),
            Arrangement.spacedBy(16.dp),
            Alignment.CenterHorizontally,
        ) {
            CircularProgressIndicator()
            Text("Abrindo a sua conta…")
            if (slow) {
                Text("Está demorando. Confira a internet.", color = Colors.muted)
                FillButton("Tentar já") { store.app.networkChanged() }
                TextButton({ store.act { logout() } }) { Text("Sair da conta") }
            }
        }
    }
}
