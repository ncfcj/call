package br.com.callserver.app

import android.view.KeyCharacterMap
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.FlowRowScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SmallFloatingActionButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.launch
import uniffi.call_mobile.AppException
import uniffi.call_mobile.Chat
import uniffi.call_mobile.ChatLink
import uniffi.call_mobile.ChatMessage
import uniffi.call_mobile.Delivery
import uniffi.call_mobile.Home
import uniffi.call_mobile.Kind

/** Uma conversa, privada ou de canal. */
@Composable
fun ChatScreen(
    store: Store,
    nav: Nav,
    channel: String,
    home: Home,
    onCall: (channel: String) -> Unit,
) {
    // Só conta como lida com ela na tela de verdade, e não com o app atrás de outro.
    LifecycleResumeEffect(channel) {
        store.app.showChat(channel)
        onPauseOrDispose { store.app.showChat(null) }
    }
    val snapshot by store.watch(channel) { chat(channel) }
    val chat = snapshot
    if (chat == null) {
        Gone("Esta conversa não está mais na sua lista.", nav)
        return
    }
    val draft = rememberSaveable(channel, stateSaver = TextFieldValue.Saver) {
        mutableStateOf(chat.draft.atEnd())
    }
    var editing by rememberSaveable(channel) { mutableStateOf<String?>(null) }
    // Apagada em outro aparelho, ou sem a permissão: a edição acaba sozinha.
    val edited = chat.messages.find { it.id == editing && it.canEdit }
    Screen(
        { ChatTitle(chat, nav) },
        nav::back,
        actions = {
            if (chat.person != null && chat.blocked == null) {
                GlyphButton(R.drawable.ic_call, "Ligar para ${chat.title}") { onCall(channel) }
            }
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            ConnectionBar(home.connection, store.app::networkChanged)
            Box(Modifier.weight(1f)) {
                when {
                    !chat.loaded && chat.messages.isEmpty() ->
                        Centered { CircularProgressIndicator() }

                    chat.messages.isEmpty() -> Centered {
                        Empty("Nada por aqui ainda", "Mande a primeira mensagem.")
                    }

                    else -> Messages(store, nav, chat) { editing = it }
                }
            }
            Text(
                chat.typing.orEmpty(),
                Modifier.padding(horizontal = 16.dp).semantics {
                    liveRegion = LiveRegionMode.Polite
                },
                color = Colors.muted,
                style = MaterialTheme.typography.bodySmall,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            val blocked = chat.blocked
            when {
                edited != null -> key(edited.id) { Editor(store, channel, edited) { editing = null } }

                blocked != null ->
                    Text(blocked, Modifier.fillMaxWidth().padding(16.dp), color = Colors.muted)

                else -> Composer(store, chat, draft)
            }
        }
    }
}

@Composable
private fun ChatTitle(chat: Chat, nav: Nav) {
    val person = chat.person
    if (person == null) {
        Title("# ${chat.title}")
        return
    }
    Row(
        Modifier.clickable(onClickLabel = "ver o perfil") { nav.card(person.id) }
            .semantics { heading() },
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Avatar(person, 36.dp)
        Column {
            Text(
                chat.title,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                style = MaterialTheme.typography.titleMedium,
            )
            Text(
                person.presence ?: "@${person.username}",
                color = Colors.muted,
                style = MaterialTheme.typography.bodySmall,
                maxLines = 1,
            )
        }
    }
}

/** Quantas mensagens antes do começo já pedem a página anterior. */
private const val NEAR = 10

@Composable
private fun Messages(store: Store, nav: Nav, chat: Chat, onEdit: (message: String) -> Unit) {
    // De baixo para cima: a mais nova fica presa ao pé, e o teclado não a esconde.
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val messages = remember(chat.messages) { chat.messages.asReversed() }
    val times = Times(now = System.currentTimeMillis())
    var selected by remember { mutableStateOf<String?>(null) }
    var deleting by rememberSaveable { mutableStateOf<String?>(null) }
    val olderFailed = loadOlder(store, chat, list)
    val onLink = openLinks(store::notice)

    // Quem está no fim acompanha as novas; quem subiu para ler fica onde está.
    val newest = messages.first()
    LaunchedEffect(newest.id) {
        if (newest.delivery == Delivery.SENDING || list.firstVisibleItemIndex <= 1) {
            list.scrollToItem(0)
        }
    }

    Box {
        LazyColumn(
            Modifier.fillMaxSize(),
            list,
            PaddingValues(vertical = 8.dp),
            reverseLayout = true,
        ) {
            itemsIndexed(messages, { _, m -> m.id }) { index, message ->
                val day = times.day(message.atMs)
                val before = messages.getOrNull(index + 1)
                val newDay = before == null || times.day(before.atMs) != day
                Column(Modifier.fillMaxWidth()) {
                    // Enquanto falta história, o dia da primeira pode ter começado antes.
                    if (newDay && (before != null || !chat.hasOlder)) DayLine(times.title(day))
                    MessageRow(
                        message,
                        times.clock(message.atMs),
                        header = message.startsGroup || newDay,
                        selected = selected == message.id,
                        onSelect = { selected = message.id.takeIf { it != selected } },
                        onCard = message.authorId?.let { { nav.card(it, chat.guild) } },
                        onImage = { nav.images(chat.channel, message.id, it) },
                        onEdit = {
                            selected = null
                            onEdit(message.id)
                        },
                        onDelete = { deleting = message.id },
                        onLink,
                        store,
                    )
                }
            }
            if (chat.hasOlder) {
                item("anteriores") {
                    Box(Modifier.fillMaxWidth().padding(16.dp), Alignment.Center) {
                        if (olderFailed.value) {
                            TextButton({ olderFailed.value = false }) {
                                Text("Não deu para buscar as anteriores. Tentar de novo")
                            }
                        } else {
                            CircularProgressIndicator()
                        }
                    }
                }
            }
        }
        val away by remember { derivedStateOf { list.firstVisibleItemIndex > 3 } }
        if (away) {
            SmallFloatingActionButton(
                { scope.launch { list.scrollToItem(0) } },
                Modifier.align(Alignment.BottomEnd).padding(16.dp),
                containerColor = Colors.raised,
            ) { Glyph(R.drawable.ic_down, "Ir para a mensagem mais nova") }
        }
    }
    deleting?.takeIf { id -> messages.any { it.id == id } }?.let { id ->
        Confirm(
            "Apagar a mensagem?",
            "Ela some para todos. Não dá para desfazer.",
            "Apagar",
            { deleting = null },
        ) { store.act { deleteMessage(chat.channel, id) } }
    }
}

/** Busca a página anterior ao chegar perto do começo. O que volta diz se a última busca falhou. */
@Composable
private fun loadOlder(
    store: Store,
    chat: Chat,
    list: LazyListState,
): MutableState<Boolean> {
    val failed = remember(chat.channel) { mutableStateOf(false) }
    val current by rememberUpdatedState(chat)
    LaunchedEffect(chat.channel) {
        snapshotFlow {
            val info = list.layoutInfo
            val near = (info.visibleItemsInfo.lastOrNull()?.index ?: 0) >=
                info.totalItemsCount - NEAR
            // A mais antiga muda a cada página: é ela que pede a próxima, e uma vez só.
            current.messages.firstOrNull()?.id.takeIf { near && current.hasOlder && !failed.value }
        }.distinctUntilChanged().filterNotNull().collect {
            try {
                store.app.loadOlder(current.channel)
            } catch (_: AppException) {
                failed.value = true
            }
        }
    }
    return failed
}

@Composable
private fun DayLine(title: String) = Row(
    Modifier.fillMaxWidth().padding(16.dp, 16.dp, 16.dp, 4.dp).semantics(true) { heading() },
    Arrangement.spacedBy(12.dp),
    Alignment.CenterVertically,
) {
    HorizontalDivider(Modifier.weight(1f))
    Text(title, color = Colors.muted, style = MaterialTheme.typography.labelMedium)
    HorizontalDivider(Modifier.weight(1f))
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun MessageRow(
    message: ChatMessage,
    time: String,
    header: Boolean,
    selected: Boolean,
    onSelect: () -> Unit,
    /** `null` numa conta apagada, que não tem perfil. */
    onCard: (() -> Unit)?,
    onImage: (index: Int) -> Unit,
    onEdit: () -> Unit,
    onDelete: () -> Unit,
    onLink: (ChatLink) -> Unit,
    store: Store,
) {
    val context = LocalContext.current
    val state = when (message.delivery) {
        Delivery.SENT -> ""
        Delivery.SENDING -> ", enviando"
        Delivery.FAILED -> ", não enviada"
    }
    Column(
        Modifier.fillMaxWidth()
            .background(if (selected) Colors.raised else Color.Transparent)
            // O toque e o toque longo mostram as mesmas ações, logo abaixo da mensagem.
            .combinedClickable(
                onClickLabel = "ver as ações",
                onLongClickLabel = "ver as ações",
                onLongClick = onSelect,
                onClick = onSelect,
            )
            .padding(start = 16.dp, end = 16.dp, top = if (header) 10.dp else 2.dp, bottom = 2.dp),
    ) {
        Row(
            Modifier.semantics(mergeDescendants = true) {
                contentDescription = "${message.author}, $time: ${message.spoken()}$state"
                // O leitor de tela lê a mensagem inteira de uma vez: os links viram ações dela.
                customActions = message.links.map { link ->
                    CustomAccessibilityAction("Abrir ${link.url}") {
                        onLink(link)
                        true
                    }
                }
            },
            Arrangement.spacedBy(12.dp),
        ) {
            when {
                !header -> Spacer(Modifier.width(40.dp))
                onCard == null -> Avatar(null, message.initials)
                else -> CardAvatar(message.author, onCard) {
                    Avatar(message.authorId, message.initials, message.photo)
                }
            }
            Column(Modifier.weight(1f)) {
                if (header) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            message.author,
                            Modifier.weight(1f, fill = false).alignByBaseline(),
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            time,
                            Modifier.alignByBaseline(),
                            color = Colors.muted,
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                }
                if (message.text.isNotEmpty()) Row(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val quiet = message.kind == Kind.CALL || message.delivery == Delivery.SENDING
                    if (message.kind == Kind.CALL) Glyph(R.drawable.ic_call, null, Colors.muted)
                    MessageText(
                        message,
                        color = when {
                            message.delivery == Delivery.FAILED -> Colors.danger
                            quiet -> Colors.muted
                            else -> Colors.text
                        },
                        onSelect,
                        onLink,
                    )
                }
                MessageImages(message, onImage)
                if (message.edited) {
                    Text(
                        "editada",
                        color = Colors.muted,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            }
        }
        if (message.delivery == Delivery.FAILED) {
            Actions {
                Text("Não enviada", color = Colors.danger)
                TextButton({ store.app.discard(message.id) }) { Text("Apagar") }
                TextButton({ store.app.resend(message.id) }) { Text("Tentar de novo") }
            }
        }
        if (selected) {
            Actions {
                Text(time, color = Colors.muted)
                if (message.text.isNotEmpty()) {
                    TextButton({
                        context.copy(message.text)
                        onSelect()
                    }) { Text("Copiar") }
                }
                message.links.singleOrNull()?.takeIf { it.end - it.start < message.text.length.toUInt() }
                    ?.let { link ->
                        TextButton({
                            context.copy(link.url)
                            onSelect()
                        }) { Text("Copiar link") }
                    }
                if (message.canEdit) TextButton(onEdit) { Text("Editar") }
                if (message.canDelete) TextButton(onDelete) { Text("Apagar") }
                if (onCard != null) TextButton(onCard) { Text("Ver perfil") }
            }
        }
    }
}

/** As ações de uma mensagem; com a letra grande, descem para outra linha. */
@Composable
private fun Actions(content: @Composable FlowRowScope.() -> Unit) = FlowRow(
    Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = 52.dp),
    Arrangement.spacedBy(8.dp),
    itemVerticalAlignment = Alignment.CenterVertically,
    content = content,
)

private fun String.atEnd() = TextFieldValue(this, TextRange(length))

/** Manda a próxima mensagem. O rascunho mora fora daqui: uma edição toma este lugar e o devolve. */
@Composable
private fun Composer(store: Store, chat: Chat, draft: MutableState<TextFieldValue>) {
    var value by draft
    val opening = store.opening.collectAsStateWithLifecycle().value[chat.channel] ?: 0
    // Enquanto uma imagem abre, a mensagem espera por ela.
    val ready = opening == 0 && (value.text.isNotBlank() || chat.attached.isNotEmpty())
    fun send() {
        if (!ready) return
        try {
            store.app.send(chat.channel, value.text)
            value = TextFieldValue()
        } catch (refused: AppException) {
            store.notice(refused.text().replaceFirstChar(Char::uppercase))
        }
    }
    TextBar(
        value,
        {
            if (it.text != value.text) store.app.draft(chat.channel, it.text)
            value = it
        },
        "Mensagem",
        ::send,
        above = { Tray(chat.attached, opening) { store.app.detach(chat.channel, it) } },
        before = { AttachButton(store, chat, Modifier.padding(bottom = 4.dp)) },
    ) { modifier ->
        GlyphButton(
            R.drawable.ic_send, "Enviar", modifier, ready, Colors.accentText, onClick = ::send,
        )
    }
}

/** Muda o texto de uma mensagem sua, no lugar do [Composer]. */
@Composable
private fun Editor(store: Store, channel: String, message: ChatMessage, onClose: () -> Unit) {
    var value by rememberSaveable(stateSaver = TextFieldValue.Saver) {
        mutableStateOf(message.text.atEnd())
    }
    var saving by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    BackHandler(onBack = onClose)
    // Só o texto muda: sem imagem, a mensagem não pode ficar vazia.
    val ready = !saving && (value.text.isNotBlank() || message.images.isNotEmpty())
    fun save() {
        if (!ready) return
        if (value.text == message.text) return onClose()
        saving = true
        scope.launch {
            try {
                store.app.editMessage(channel, message.id, value.text)
                onClose()
            } catch (refused: AppException) {
                store.notice(refused.text().replaceFirstChar(Char::uppercase))
            } finally {
                saving = false
            }
        }
    }
    TextBar(
        value,
        { value = it },
        "Mensagem editada",
        ::save,
        Modifier.focusRequester(focus),
        above = {
            Row(
                Modifier.fillMaxWidth().padding(start = 16.dp, end = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Editando a mensagem", Modifier.weight(1f), color = Colors.muted)
                GlyphButton(R.drawable.ic_close, "Cancelar a edição", onClick = onClose)
            }
        },
    ) { modifier ->
        GlyphButton(
            R.drawable.ic_check, "Salvar", modifier, ready, Colors.accentText, onClick = ::save,
        )
    }
}

/** O campo de texto do pé da conversa, com o que vem em cima, antes e depois dele. */
@Composable
private fun TextBar(
    value: TextFieldValue,
    onChange: (TextFieldValue) -> Unit,
    label: String,
    onEnter: () -> Unit,
    modifier: Modifier = Modifier,
    above: @Composable () -> Unit = {},
    before: @Composable () -> Unit = {},
    action: @Composable (Modifier) -> Unit,
) = Surface(color = Colors.panel) {
    Column {
        above()
        Row(
            Modifier.fillMaxWidth().padding(8.dp),
            Arrangement.spacedBy(4.dp),
            Alignment.Bottom,
        ) {
            before()
            TextField(
                value,
                onChange,
                modifier.weight(1f).border(1.dp, Colors.fieldBorder, CORNER).onPreviewKeyEvent {
                    // Só num teclado de verdade (DeX, Bluetooth): no da tela, Enter quebra linha.
                    val typed = it.nativeKeyEvent.deviceId > KeyCharacterMap.VIRTUAL_KEYBOARD &&
                        it.key == Key.Enter && !it.isShiftPressed
                    if (typed && it.type == KeyEventType.KeyDown) onEnter()
                    typed
                },
                placeholder = { Text(label) },
                maxLines = 5,
                shape = CORNER,
                keyboardOptions =
                    KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                colors = TextFieldDefaults.colors(
                    focusedContainerColor = Colors.raised,
                    unfocusedContainerColor = Colors.raised,
                    focusedIndicatorColor = Color.Transparent,
                    unfocusedIndicatorColor = Color.Transparent,
                ),
            )
            action(Modifier.padding(bottom = 4.dp))
        }
    }
}
