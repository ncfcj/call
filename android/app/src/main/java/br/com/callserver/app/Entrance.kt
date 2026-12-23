package br.com.callserver.app

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.call_mobile.AppException

/** Entrar ou criar a conta. */
@Composable
fun EntranceScreen(store: Store) {
    var register by rememberSaveable { mutableStateOf(false) }
    var login by rememberSaveable { mutableStateOf("") }
    var username by rememberSaveable { mutableStateOf("") }
    var name by rememberSaveable { mutableStateOf("") }
    var invite by rememberSaveable { mutableStateOf("") }
    // Fora do estado salvo: o Android o grava em disco.
    var password by remember { mutableStateOf("") }
    var error by rememberSaveable { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val focus = LocalFocusManager.current

    val ready = login.isNotBlank() && password.isNotEmpty() &&
        (!register || username.isNotBlank() && name.isNotBlank())
    fun submit() {
        if (busy || !ready) return
        busy = true
        error = null
        focus.clearFocus()
        scope.launch {
            try {
                if (register) {
                    store.app.register(login, username, name, password, invite)
                } else {
                    store.app.login(login, password)
                }
                // Deu certo: esta tela sai sozinha, quando o miolo avisar.
            } catch (refused: AppException) {
                error = refused.text().replaceFirstChar(Char::uppercase)
            } finally {
                busy = false
            }
        }
    }

    Column(
        Modifier.fillMaxSize().safeDrawingPadding().verticalScroll(rememberScrollState())
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(Modifier.widthIn(max = 420.dp), Arrangement.spacedBy(12.dp)) {
            Text(
                "Call",
                Modifier.padding(top = 24.dp).semantics { heading() },
                style = MaterialTheme.typography.displaySmall,
            )
            PrimaryTabRow(if (register) 1 else 0, containerColor = Colors.background) {
                for ((label, value) in listOf("Entrar" to false, "Criar conta" to true)) {
                    Tab(
                        register == value,
                        {
                            register = value
                            error = null
                        },
                        enabled = !busy,
                        text = { Text(label) },
                        unselectedContentColor = Colors.muted,
                    )
                }
            }
            Field(
                "Login", login, { login = it }, !busy,
                type = if (register) ContentType.NewUsername else ContentType.Username,
                hint = "Só você sabe o login. Os outros veem o nome de usuário.".takeIf { register },
            )
            if (register) {
                Field(
                    "Nome de usuário", username, { username = it }, !busy,
                    hint = "O @ que os outros veem: letras minúsculas, números, _ e ponto.",
                )
                Field(
                    "Nome de exibição", name, { name = it }, !busy,
                    capitalization = KeyboardCapitalization.Words,
                )
            }
            Password(password, { password = it }, !busy, register, ::submit)
            if (register) {
                Field(
                    "Código de convite", invite, { invite = it }, !busy,
                    hint = "Peça a quem já usa o Call.", last = true, onDone = ::submit,
                )
            }
            error?.let {
                Text(
                    it,
                    Modifier.semantics { liveRegion = LiveRegionMode.Assertive },
                    color = MaterialTheme.colorScheme.error,
                )
            }
            FillButton(
                when {
                    busy -> "Aguarde…"
                    register -> "Criar conta"
                    else -> "Entrar"
                },
                Modifier.fillMaxWidth(),
                enabled = ready && !busy,
                onClick = ::submit,
            )
        }
    }
}

@Composable
private fun Field(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    enabled: Boolean,
    type: ContentType? = null,
    hint: String? = null,
    capitalization: KeyboardCapitalization = KeyboardCapitalization.None,
    last: Boolean = false,
    onDone: () -> Unit = {},
) = OutlinedTextField(
    value,
    onChange,
    Modifier.fillMaxWidth().semantics { type?.let { contentType = it } },
    enabled,
    label = { Text(label) },
    supportingText = hint?.let { { Text(it) } },
    singleLine = true,
    keyboardOptions = KeyboardOptions(
        capitalization = capitalization,
        autoCorrectEnabled = false,
        imeAction = if (last) ImeAction.Done else ImeAction.Next,
    ),
    keyboardActions = KeyboardActions(onDone = { onDone() }),
)

@Composable
private fun Password(
    value: String,
    onChange: (String) -> Unit,
    enabled: Boolean,
    new: Boolean,
    onDone: () -> Unit,
) {
    var visible by remember { mutableStateOf(false) }
    OutlinedTextField(
        value,
        onChange,
        Modifier.fillMaxWidth().semantics {
            contentType = if (new) ContentType.NewPassword else ContentType.Password
        },
        enabled,
        label = { Text("Senha") },
        supportingText = if (new) ({ Text("Pelo menos 8 caracteres.") }) else null,
        singleLine = true,
        visualTransformation =
            if (visible) VisualTransformation.None else PasswordVisualTransformation(),
        trailingIcon = {
            TextButton({ visible = !visible }) { Text(if (visible) "Ocultar" else "Mostrar") }
        },
        keyboardOptions = KeyboardOptions(
            keyboardType = KeyboardType.Password,
            imeAction = if (new) ImeAction.Next else ImeAction.Done,
        ),
        keyboardActions = KeyboardActions(onDone = { onDone() }),
    )
}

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
