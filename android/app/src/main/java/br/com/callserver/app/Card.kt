package br.com.callserver.app

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import uniffi.call_mobile.AppException
import uniffi.call_mobile.CallAppInterface
import uniffi.call_mobile.Card
import uniffi.call_mobile.Friendship
import uniffi.call_mobile.Person
import uniffi.call_mobile.PictureKind
import uniffi.call_mobile.Profile
import uniffi.call_mobile.Status

val Status.label
    get() = when (this) {
        Status.AVAILABLE -> "Disponível"
        Status.AWAY -> "Ausente"
        Status.BUSY -> "Ocupado"
        Status.INVISIBLE -> "Invisível"
    }

private val Status.hint
    get() = when (this) {
        Status.AVAILABLE -> "Pode falar com você"
        Status.AWAY -> "Pode demorar a responder"
        Status.BUSY -> "O computador não toca som de mensagem nova; as ligações continuam tocando"
        Status.INVISIBLE -> "Os outros veem você offline"
    }

/** Como a pessoa está, dito ao lado do nome; `null` offline. */
val Person.presence
    get() = when {
        !online -> null
        status == Status.AVAILABLE -> "online"
        else -> status.label.lowercase()
    }

/** O desenho do status: além da cor, cada um tem a sua forma. */
@Composable
fun StatusMark(status: Status, size: Dp = 12.dp) {
    val (icon, color) = when (status) {
        Status.AVAILABLE -> R.drawable.ic_available to Colors.speaking
        Status.AWAY -> R.drawable.ic_asleep to Colors.warning
        Status.BUSY -> R.drawable.ic_busy to Colors.danger
        Status.INVISIBLE -> R.drawable.ic_offline to Colors.muted
    }
    Icon(painterResource(icon), null, Modifier.size(size), color)
}

/** O banner de alguém ou, sem ele, uma faixa na cor da pessoa. */
@Composable
fun Banner(person: String, banner: String?, modifier: Modifier = Modifier) {
    val picture = rememberPicture(PictureKind.BANNER, banner)
    val box = modifier.fillMaxWidth().aspectRatio(3f).clip(BIG_CORNER)
    if (picture != null) {
        Image(picture, null, box, contentScale = ContentScale.Crop)
    } else {
        Box(box.background(Colors.person(person)))
    }
}

/** De quem é o cartão aberto, e de que grupo ele abriu. */
data class CardOf(val user: String, val guild: String?)

/** O que se abre por cima da tela, de baixo para cima. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Sheet(onClose: () -> Unit, content: @Composable ColumnScope.() -> Unit) =
    ModalBottomSheet(
        onClose,
        // Inteiro de uma vez: pela metade, os botões ficariam escondidos.
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        containerColor = Colors.panel,
        contentColor = Colors.text,
    ) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).navigationBarsPadding()
                .padding(16.dp, 0.dp, 16.dp, 16.dp),
            Arrangement.spacedBy(16.dp),
            content = content,
        )
    }

/** O cartão de perfil de alguém. */
@Composable
fun CardSheet(store: Store, nav: Nav, of: CardOf, onCall: (channel: String) -> Unit) {
    val snapshot by store.watch(of) { card(of.user, of.guild) }
    // Alguém que saiu de todas as listas enquanto o cartão abria.
    val card = snapshot ?: return
    val person = card.person
    var profile by remember(of) { mutableStateOf<Profile?>(null) }
    var failed by remember(of) { mutableStateOf<String?>(null) }
    LaunchedEffect(of) {
        try {
            profile = store.app.profile(of.user)
        } catch (refused: AppException) {
            failed = refused.text()
        }
    }
    val close = { nav.card = null }
    Sheet(close) {
        Banner(person.id, profile?.banner)
        Row(
            Modifier.semantics(mergeDescendants = true) { heading() },
            Arrangement.spacedBy(16.dp),
            Alignment.CenterVertically,
        ) {
            Avatar(person, 72.dp, marked = false)
            Column(Modifier.weight(1f), Arrangement.spacedBy(2.dp)) {
                Text(person.name, style = MaterialTheme.typography.titleLarge)
                Text("@${person.username}", color = Colors.muted)
                if (card.seen) PresenceLine(person)
                card.role?.let { Text(it, color = Colors.muted) }
            }
        }
        val details = profile
        if (details != null) {
            Details(details)
        } else {
            Text(failed ?: "Carregando…", color = Colors.muted)
        }
        Actions(store, nav, card, onCall) { action ->
            close()
            action()
        }
    }
}

@Composable
private fun PresenceLine(person: Person) = Row(
    horizontalArrangement = Arrangement.spacedBy(6.dp),
    verticalAlignment = Alignment.CenterVertically,
) {
    StatusMark(if (person.online) person.status else Status.INVISIBLE)
    Text(
        if (person.online) person.status.label else "Offline",
        color = Colors.muted,
        style = MaterialTheme.typography.bodyMedium,
    )
}

@Composable
private fun Details(profile: Profile) {
    val texts = profile.texts
    if (texts.about.isNotEmpty()) Text(texts.about)
    if (texts.games.isNotEmpty()) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Small("Jogos favoritos")
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                for (game in texts.games) {
                    Text(
                        game,
                        Modifier.background(Colors.raised, CORNER).padding(10.dp, 4.dp),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
        }
    }
    if (texts.steam.isNotEmpty()) {
        val context = LocalContext.current
        Row(
            Modifier.fillMaxWidth().heightIn(min = 48.dp)
                .clickable(onClickLabel = "copiar") { context.copy(texts.steam) },
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Small("Na Steam")
                Text(texts.steam)
            }
            Text(
                "Copiar",
                // O toque na linha já diz isso a quem ouve a tela.
                Modifier.clearAndSetSemantics {},
                color = Colors.accentText,
            )
        }
    }
    Small("No Call desde ${Times(now = profile.sinceMs).month(profile.sinceMs)}")
}

@Composable
private fun Small(text: String) =
    Text(text, color = Colors.muted, style = MaterialTheme.typography.bodySmall)

/** O próximo passo com essa pessoa. [leave] fecha o cartão antes. */
@Composable
private fun Actions(
    store: Store,
    nav: Nav,
    card: Card,
    onCall: (channel: String) -> Unit,
    leave: (() -> Unit) -> Unit,
) {
    val person = card.person
    fun act(action: suspend CallAppInterface.() -> Unit) = leave { store.act(action) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        when (card.friendship) {
            Friendship.MYSELF -> {
                Main("Editar perfil") { leave(nav::profile) }
                Other("Mudar o status") { leave { nav.status = true } }
            }

            Friendship.FRIEND -> {
                Main("Enviar mensagem") { act { nav.chat(openDm(person.id)) } }
                Other("Ligar") { act { onCall(openDm(person.id)) } }
            }

            Friendship.INCOMING -> {
                Main("Aceitar amizade") { act { acceptFriend(person.id) } }
                Other("Recusar") { act { dropRequest(person.id) } }
            }

            Friendship.OUTGOING ->
                Other("Cancelar pedido de amizade") { act { dropRequest(person.id) } }

            Friendship.STRANGER -> Main("Adicionar amigo") { act { addFriend(person.username) } }
        }
    }
}

@Composable
private fun Main(label: String, onClick: () -> Unit) =
    FillButton(label, Modifier.fillMaxWidth(), onClick = onClick)

@Composable
private fun Other(label: String, onClick: () -> Unit) = OutlinedButton(
    onClick,
    Modifier.fillMaxWidth().heightIn(min = 48.dp),
    shape = CORNER,
) { Text(label, color = Colors.text) }

/** Escolher o que os outros veem de você. */
@Composable
fun StatusSheet(store: Store, now: Status, onClose: () -> Unit) = Sheet(onClose) {
    Text(
        "Seu status",
        Modifier.semantics { heading() },
        style = MaterialTheme.typography.titleLarge,
    )
    Column(Modifier.selectableGroup()) {
        for (status in Status.entries) {
            Row(
                Modifier.fillMaxWidth().heightIn(min = 56.dp).selectable(
                    status == now, role = Role.RadioButton,
                ) {
                    onClose()
                    if (status != now) store.act { setStatus(status) }
                }.padding(vertical = 8.dp),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                StatusMark(status, 16.dp)
                Column(Modifier.weight(1f)) {
                    Text(status.label)
                    Text(
                        status.hint,
                        color = Colors.muted,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                RadioButton(status == now, null)
            }
        }
    }
}

/** A foto de alguém que abre o cartão com um toque. */
@Composable
fun CardAvatar(name: String, onOpen: () -> Unit, avatar: @Composable () -> Unit) = Box(
    Modifier.clip(CORNER).clickable(onClickLabel = "ver o perfil", onClick = onOpen)
        .semantics { contentDescription = "Foto de $name" },
) { avatar() }
