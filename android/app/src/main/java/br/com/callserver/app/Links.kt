package br.com.callserver.app

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextDecoration
import uniffi.call_mobile.ChatLink
import uniffi.call_mobile.ChatMessage

/**
 * O que fazer ao tocar num link: abrir no navegador. Se o site não é o que se lê na mensagem,
 * mostra o de verdade e pergunta antes. O endereço já chega validado do miolo: só `http` e `https`.
 */
@Composable
fun openLinks(onRefused: (String) -> Unit): (ChatLink) -> Unit {
    val browser = LocalUriHandler.current
    var asking by remember { mutableStateOf<ChatLink?>(null) }
    fun open(link: ChatLink) {
        try {
            browser.openUri(link.url)
        } catch (_: IllegalArgumentException) {
            onRefused("Nenhum app deste celular abre o link.")
        }
    }
    asking?.let { link ->
        Confirm(
            "Abrir outro site?",
            "Este link não leva ao site que aparece na mensagem. Ele abre ${link.realSite}.",
            "Abrir",
            onDismiss = { asking = null },
        ) { open(link) }
    }
    return { link -> if (link.realSite == null) open(link) else asking = link }
}

/**
 * O texto de uma mensagem, com os links destacados. O toque num link o abre; em outro lugar, ou
 * demorado, mostra as ações da mensagem ([onSelect]), como no resto dela.
 */
@Composable
fun MessageText(
    message: ChatMessage,
    color: Color,
    onSelect: () -> Unit,
    onLink: (ChatLink) -> Unit,
) {
    if (message.links.isEmpty()) {
        Text(message.text, color = color)
        return
    }
    val accent = Colors.accentText
    val text = remember(message.text, message.links, accent) {
        buildAnnotatedString {
            append(message.text)
            val style = SpanStyle(accent, textDecoration = TextDecoration.Underline)
            message.links.forEach { addStyle(style, it.start.toInt(), it.end.toInt()) }
        }
    }
    var layout by remember { mutableStateOf<TextLayoutResult?>(null) }
    val links by rememberUpdatedState(message.links)
    val select by rememberUpdatedState(onSelect)
    val follow by rememberUpdatedState(onLink)
    Text(
        text,
        Modifier.pointerInput(Unit) {
            detectTapGestures(
                onLongPress = { select() },
                onTap = { at ->
                    val touched = layout?.letterAt(at)?.toUInt()
                    val link = links.find { touched != null && touched in it.start..<it.end }
                    if (link != null) follow(link) else select()
                },
            )
        },
        color = color,
        onTextLayout = { layout = it },
    )
}

/** A letra embaixo do dedo. Depois do fim da linha não há nenhuma. */
private fun TextLayoutResult.letterAt(at: Offset): Int? {
    // A posição é a do espaço entre duas letras mais perto: a tocada é uma das duas.
    val near = getOffsetForPosition(at)
    return listOf(near, near - 1).find {
        it in layoutInput.text.indices && getBoundingBox(it).contains(at)
    }
}
