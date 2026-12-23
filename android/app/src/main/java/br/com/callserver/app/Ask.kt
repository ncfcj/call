package br.com.callserver.app

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import uniffi.call_mobile.AppException

@Composable
fun AddFriendScreen(store: Store, nav: Nav) = AskScreen(
    "Adicionar amigo",
    "Nome de usuário",
    "O @ que aparece embaixo do nome dele.",
    "Enviar pedido",
    nav,
) {
    store.app.addFriend(it)
    store.notice("Pedido enviado.")
    nav.back()
}

@Composable
fun JoinScreen(store: Store, nav: Nav) = AskScreen(
    "Entrar em um servidor",
    "Código do convite",
    "Quem está no servidor gera o código no app do PC.",
    "Entrar",
    nav,
) {
    val guild = store.app.joinGuild(it)
    nav.back()
    nav.guild(guild)
}

/** Pede um texto curto e faz algo com ele. O erro fica no campo, sem perder o que se digitou. */
@Composable
private fun AskScreen(
    title: String,
    label: String,
    hint: String,
    action: String,
    nav: Nav,
    onSubmit: suspend (String) -> Unit,
) {
    var value by rememberSaveable { mutableStateOf("") }
    var error by rememberSaveable { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    fun submit() {
        if (busy || value.isBlank()) return
        busy = true
        error = null
        scope.launch {
            try {
                onSubmit(value.trim())
            } catch (refused: AppException) {
                error = refused.text().replaceFirstChar(Char::uppercase)
            } finally {
                busy = false
            }
        }
    }
    Screen({ Title(title) }, nav::back) { padding ->
        Column(
            Modifier.padding(padding).verticalScroll(rememberScrollState()).padding(16.dp),
            Arrangement.spacedBy(16.dp),
        ) {
            OutlinedTextField(
                value,
                { value = it },
                Modifier.fillMaxWidth().focusRequester(focus),
                // Sem fechar o teclado enquanto espera: a pessoa pode ter de corrigir.
                readOnly = busy,
                label = { Text(label) },
                supportingText = { Text(error ?: hint) },
                isError = error != null,
                singleLine = true,
                keyboardOptions =
                    KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { submit() }),
            )
            FillButton(
                if (busy) "Aguarde…" else action,
                Modifier.fillMaxWidth(),
                enabled = !busy && value.isNotBlank(),
                onClick = ::submit,
            )
        }
    }
}
