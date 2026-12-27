package br.com.callserver.app

import android.os.SystemClock
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.focus.FocusManager
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.call_mobile.AppException
import uniffi.call_mobile.CallAppInterface
import uniffi.call_mobile.CodeRequest

/** Um pedido de formulário por vez, com a recusa para mostrar nele. */
class Asking(private val scope: CoroutineScope, private val focus: FocusManager) {
    var busy by mutableStateOf(false)
        private set
    var error by mutableStateOf<String?>(null)

    fun ask(store: Store, onRefused: () -> Unit = {}, action: suspend CallAppInterface.() -> Unit) {
        if (busy) return
        busy = true
        error = null
        focus.clearFocus()
        scope.launch {
            try {
                store.app.action()
            } catch (refused: AppException) {
                error = refused.text().replaceFirstChar(Char::uppercase)
                onRefused()
            } finally {
                busy = false
            }
        }
    }
}

@Composable
fun rememberAsking(): Asking {
    val scope = rememberCoroutineScope()
    val focus = LocalFocusManager.current
    return remember { Asking(scope, focus) }
}

/** O código que foi para o e-mail, e desde quando se conta o tempo para pedir outro. */
data class SentCode(
    val challenge: String,
    val email: String?,
    val digits: Int,
    val resendSecs: Int,
    val at: Long = SystemClock.elapsedRealtime(),
) {
    constructor(request: CodeRequest) : this(
        request.challenge, request.email, request.digits.toInt(), request.resendSecs.toInt(),
    )

    fun waitSecs(now: Long) = (resendSecs - (now - at) / 1_000).coerceAtLeast(0)

    companion object {
        val Saver = listSaver<SentCode?, Any?>(
            { it?.run { listOf(challenge, email, digits, resendSecs, at) }.orEmpty() },
            {
                if (it.isEmpty()) null
                else SentCode(it[0] as String, it[1] as String?, it[2] as Int, it[3] as Int, it[4] as Long)
            },
        )
    }
}

/** Pede o código de [sent] e, com [newPassword], a senha nova junto. */
@Composable
fun CodeForm(
    store: Store,
    asking: Asking,
    sent: SentCode,
    action: String,
    onSent: (SentCode) -> Unit,
    newPassword: Boolean = false,
    onCode: suspend CallAppInterface.(code: String, password: String?) -> Unit,
) {
    var code by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    val first = remember { FocusRequester() }
    // Também depois de um código recusado: o pedido desliga o campo, e ele perde o foco.
    LaunchedEffect(asking.busy, asking.error) { if (!asking.busy && code.isEmpty()) first.requestFocus() }

    // Uma função: o último número chama o submit antes de a tela se desenhar de novo.
    fun ready() = code.length == sent.digits && (!newPassword || password.isNotEmpty())
    fun submit() {
        if (!ready()) return
        // Com a senha junto, o erro pode ser dela: o código fica.
        asking.ask(store, onRefused = { if (!newPassword) code = "" }) {
            onCode(code, password.takeIf { newPassword })
        }
    }
    Text(
        if (sent.email != null) {
            "Digite o código de ${sent.digits} números que mandamos para ${sent.email}."
        } else {
            "Se a conta existir e tiver um e-mail, mandamos um código de ${sent.digits} números para ele."
        },
        color = Colors.muted,
    )
    OutlinedTextField(
        code,
        { typed ->
            val before = code
            code = typed.filter { it in '0'..'9' }.take(sent.digits)
            // Com a senha nova na mesma tela, quem termina é o botão.
            if (code != before && !newPassword) submit()
        },
        Modifier.fillMaxWidth().focusRequester(first)
            .semantics { contentType = ContentType.SmsOtpCode },
        !asking.busy,
        label = { Text("Código") },
        singleLine = true,
        keyboardOptions = KeyboardOptions(
            keyboardType = KeyboardType.Number,
            imeAction = if (newPassword) ImeAction.Next else ImeAction.Done,
        ),
        keyboardActions = KeyboardActions(onDone = { submit() }),
    )
    if (newPassword) {
        Password("Senha nova", password, { password = it }, !asking.busy, true, ::submit)
    }
    ErrorText(asking.error)
    SubmitButton(action, asking, ready(), ::submit)

    var now by remember { mutableLongStateOf(SystemClock.elapsedRealtime()) }
    LaunchedEffect(sent) {
        do {
            now = SystemClock.elapsedRealtime()
            delay(1_000)
        } while (sent.waitSecs(now) > 0)
    }
    val wait = sent.waitSecs(now)
    Text("Não chegou? Olhe também o spam.", color = Colors.muted)
    TextButton(
        {
            asking.ask(store) {
                resendCode(sent.challenge)
                code = ""
                onSent(sent.copy(at = SystemClock.elapsedRealtime()))
            }
        },
        Modifier.fillMaxWidth(),
        enabled = wait == 0L && !asking.busy,
    ) {
        Text(if (wait > 0) "Mandar outro código em $wait s" else "Mandar outro código")
    }
}

@Composable
fun SubmitButton(label: String, asking: Asking, ready: Boolean, onClick: () -> Unit) = FillButton(
    if (asking.busy) "Aguarde…" else label,
    Modifier.fillMaxWidth(),
    enabled = ready && !asking.busy,
    onClick = onClick,
)

@Composable
fun ErrorText(error: String?) {
    Text(
        error ?: return,
        Modifier.semantics { liveRegion = LiveRegionMode.Assertive },
        color = MaterialTheme.colorScheme.error,
    )
}

@Composable
fun Field(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    enabled: Boolean,
    type: ContentType? = null,
    hint: String? = null,
    capitalization: KeyboardCapitalization = KeyboardCapitalization.None,
    keyboard: KeyboardType = KeyboardType.Text,
    onDone: (() -> Unit)? = null,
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
        keyboardType = keyboard,
        imeAction = if (onDone == null) ImeAction.Next else ImeAction.Done,
    ),
    keyboardActions = KeyboardActions(onDone = { onDone?.invoke() }),
)

@Composable
fun EmailField(
    value: String,
    onChange: (String) -> Unit,
    enabled: Boolean,
    hint: String? = null,
    onDone: (() -> Unit)? = null,
) = Field(
    "E-mail", value, onChange, enabled, ContentType.EmailAddress, hint,
    keyboard = KeyboardType.Email, onDone = onDone,
)

/** [new] é uma senha que se cria agora, e não a que a pessoa já tem. */
@Composable
fun Password(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    enabled: Boolean,
    new: Boolean,
    onDone: (() -> Unit)?,
) {
    var visible by remember { mutableStateOf(false) }
    OutlinedTextField(
        value,
        onChange,
        Modifier.fillMaxWidth().semantics {
            contentType = if (new) ContentType.NewPassword else ContentType.Password
        },
        enabled,
        label = { Text(label) },
        supportingText = if (new) ({ Text("Pelo menos 8 caracteres.") }) else null,
        singleLine = true,
        visualTransformation =
            if (visible) VisualTransformation.None else PasswordVisualTransformation(),
        trailingIcon = {
            TextButton({ visible = !visible }) { Text(if (visible) "Ocultar" else "Mostrar") }
        },
        keyboardOptions = KeyboardOptions(
            keyboardType = KeyboardType.Password,
            imeAction = if (onDone == null) ImeAction.Next else ImeAction.Done,
        ),
        keyboardActions = KeyboardActions(onDone = { onDone?.invoke() }),
    )
}
