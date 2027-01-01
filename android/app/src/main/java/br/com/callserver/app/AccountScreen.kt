package br.com.callserver.app

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import uniffi.call_mobile.AccountPage
import uniffi.call_mobile.AppException
import uniffi.call_mobile.CallAppInterface
import uniffi.call_mobile.Home

/** O que se troca na conta: uma coisa por vez. */
private enum class Change(val title: String) {
    Name("Trocar o nome exibido"),
    Username("Trocar o nome de usuário"),
    Login("Trocar o login"),
    Email("Trocar o e-mail"),
    Password("Trocar a senha"),
}

/** Os nomes, o e-mail, a senha e os aparelhos com a conta aberta. */
@Composable
fun AccountScreen(store: Store, nav: Nav, home: Home) {
    var changing by rememberSaveable { mutableStateOf<Change?>(null) }
    var page by remember { mutableStateOf<AccountPage?>(null) }
    var failed by remember { mutableStateOf<String?>(null) }
    var round by remember { mutableIntStateOf(0) }
    fun reload() {
        round += 1
    }
    LaunchedEffect(round) {
        failed = null
        try {
            page = store.app.account()
        } catch (refused: AppException) {
            failed = refused.text()
        }
    }
    val change = changing
    val done = { said: String ->
        changing = null
        store.notice(said)
        reload()
    }
    BackHandler(change != null) { changing = null }
    Screen(
        { Title(change?.title ?: "Conta") },
        onBack = { if (change == null) nav.back() else changing = null },
    ) { padding ->
        val body = Modifier.fillMaxSize().padding(padding).imePadding()
            .verticalScroll(rememberScrollState())
        val now = page
        when {
            change == Change.Name -> Form(body) {
                DisplayNameForm(store, home.me.name) { done("Nome trocado. Os outros já veem o novo.") }
            }

            change == Change.Username -> Form(body) {
                UniqueNameForm(
                    store, "Nome de usuário novo",
                    "Letras minúsculas, números, _ e ponto. Dá para trocar uma vez a cada 30 dias, " +
                        "e o antigo fica guardado por esse tempo.",
                    { name, password -> changeUsername(name, password) },
                ) { done("Nome trocado. Os outros já veem o novo.") }
            }

            change == Change.Login -> Form(body) {
                UniqueNameForm(
                    store, "Login novo", "É com ele que você entra. Ninguém mais o vê.",
                    { name, password -> changeLogin(name, password) },
                ) { done("Login trocado. Use o novo para entrar.") }
            }

            change == Change.Email -> Form(body) { EmailForm(store) { done("E-mail trocado.") } }
            change == Change.Password -> Form(body) {
                PasswordForm(store) { done("Senha trocada. Os outros aparelhos saíram da conta.") }
            }

            now != null -> Column(body) { Page(store, home, now, ::reload) { changing = it } }
            else -> Centered {
                failed?.let {
                    Empty("Não consegui abrir a conta", it) { FillButton("Tentar de novo", onClick = ::reload) }
                } ?: CircularProgressIndicator()
            }
        }
    }
}

@Composable
private fun Form(modifier: Modifier, content: @Composable ColumnScope.() -> Unit) =
    Column(modifier.padding(16.dp), Arrangement.spacedBy(12.dp), content = content)

@Composable
private fun Page(
    store: Store,
    home: Home,
    page: AccountPage,
    reload: () -> Unit,
    change: (Change) -> Unit,
) {
    // Também no erro: o aparelho pode ter saído por outro caminho.
    fun end(action: suspend CallAppInterface.() -> Unit) = store.act {
        try {
            action()
        } finally {
            reload()
        }
    }
    @Composable
    fun Changeable(title: String, now: String, what: Change) =
        Line(title, subtitle = now, onClickLabel = "trocar", onClick = { change(what) }) {
            Text("Trocar", color = Colors.accentText)
        }
    Changeable("Nome exibido", home.me.name, Change.Name)
    Changeable("Nome de usuário", "@${home.me.username}", Change.Username)
    Changeable("Login", "${page.login}, só você vê", Change.Login)
    page.email?.let { Changeable("E-mail", it, Change.Email) }
    Changeable("Senha", "••••••••", Change.Password)
    Section("Aparelhos com a conta aberta")
    for (session in page.sessions) {
        Line(session.device, subtitle = if (session.current) "Este aparelho" else session.used) {
            if (!session.current) TextButton({ end { endSession(session.id) } }) { Text("Encerrar") }
        }
    }
    if (page.sessions.count { !it.current } > 1) {
        TextButton({ end { endOtherSessions() } }, Modifier.padding(horizontal = 4.dp)) {
            Text("Encerrar todos os outros")
        }
    }
}

@Composable
private fun DisplayNameForm(store: Store, now: String, onDone: () -> Unit) {
    var name by rememberSaveable { mutableStateOf(now) }
    val asking = rememberAsking()
    val ready = name.isNotBlank()
    fun submit() {
        if (!ready) return
        asking.ask(store) {
            changeDisplayName(name)
            onDone()
        }
    }
    Field(
        "Nome exibido", name, { name = it }, !asking.busy,
        hint = "É o que aparece nas conversas e nas salas.",
        capitalization = KeyboardCapitalization.Words,
        onDone = ::submit,
    )
    ErrorText(asking.error)
    SubmitButton("Salvar", asking, ready, ::submit)
}

/** O `@` ou o login: pedem a senha, porque ninguém mais pode ter o mesmo. */
@Composable
private fun UniqueNameForm(
    store: Store,
    label: String,
    hint: String,
    onName: suspend CallAppInterface.(name: String, password: String) -> Unit,
    onDone: () -> Unit,
) {
    var name by rememberSaveable { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    val asking = rememberAsking()
    val ready = name.isNotBlank() && password.isNotEmpty()
    fun submit() {
        if (!ready) return
        asking.ask(store) {
            onName(name, password)
            onDone()
        }
    }
    Field(label, name, { name = it }, !asking.busy, hint = hint)
    Password("Senha atual", password, { password = it }, !asking.busy, false, ::submit)
    ErrorText(asking.error)
    SubmitButton("Salvar", asking, ready, ::submit)
}

@Composable
private fun EmailForm(store: Store, onDone: () -> Unit) {
    var email by rememberSaveable { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var sent by rememberSaveable(stateSaver = SentCode.Saver) { mutableStateOf<SentCode?>(null) }
    val asking = rememberAsking()
    sent?.let { code ->
        CodeForm(store, asking, code, "Confirmar", { sent = it }) { typed, _ ->
            verifyEmail(code.challenge, typed)
            onDone()
        }
        return
    }
    val ready = email.isNotBlank() && password.isNotEmpty()
    fun submit() {
        if (ready) asking.ask(store) { sent = SentCode(changeEmail(email, password)) }
    }
    EmailField(email, { email = it }, !asking.busy, "O novo. Ele só vale depois do código.")
    Password("Senha atual", password, { password = it }, !asking.busy, false, ::submit)
    ErrorText(asking.error)
    SubmitButton("Mandar o código", asking, ready, ::submit)
}

@Composable
private fun PasswordForm(store: Store, onDone: () -> Unit) {
    var password by remember { mutableStateOf("") }
    var new by remember { mutableStateOf("") }
    val asking = rememberAsking()
    val ready = password.isNotEmpty() && new.isNotEmpty()
    fun submit() {
        if (!ready) return
        asking.ask(store) {
            changePassword(password, new)
            onDone()
        }
    }
    Text("Os outros aparelhos saem da conta.", color = Colors.muted)
    Password("Senha atual", password, { password = it }, !asking.busy, false, null)
    Password("Senha nova", new, { new = it }, !asking.busy, true, ::submit)
    ErrorText(asking.error)
    SubmitButton("Trocar a senha", asking, ready, ::submit)
}
