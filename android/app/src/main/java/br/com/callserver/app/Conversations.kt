package br.com.callserver.app

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import uniffi.call_mobile.Conversation
import uniffi.call_mobile.Home
import uniffi.call_mobile.Person

/** As conversas privadas, os amigos e os pedidos. */
@Composable
fun ConversationsScreen(store: Store, nav: Nav, home: Home) {
    var leaving by remember { mutableStateOf<Person?>(null) }
    val times = Times(now = System.currentTimeMillis())
    val nothing = home.conversations.isEmpty() && home.friends.isEmpty() &&
        home.incoming.isEmpty() && home.outgoing.isEmpty()

    Screen(
        { Title("Conversas") },
        actions = {
            GlyphButton(R.drawable.ic_add_person, "Adicionar amigo") { nav.addFriend() }
        },
        bottomBar = { TabBar(store, nav, home) },
    ) { padding ->
        Column(Modifier.padding(padding)) {
            ConnectionBar(home.connection, store.app::networkChanged)
            LazyColumn(Modifier.fillMaxSize()) {
                if (nothing) {
                    item {
                        Empty(
                            "Ninguém por aqui ainda",
                            "Adicione um amigo pelo nome de usuário dele para conversar.",
                        ) { FillButton("Adicionar amigo") { nav.addFriend() } }
                    }
                }
                incoming(home.incoming, store, nav)
                if (home.conversations.isNotEmpty() && home.incoming.isNotEmpty()) {
                    // Sem pedidos em cima, o título da tela já diz.
                    item { Section("Conversas recentes") }
                }
                items(home.conversations, { it.channel }) {
                    ConversationLine(it, times) { nav.chat(it.channel) }
                }
                friends(home.friends, store, nav) { leaving = it }
                outgoing(home.outgoing, store, nav)
            }
        }
    }

    leaving?.let { friend ->
        Confirm(
            "Desfazer a amizade com ${friend.name}?",
            "Vocês deixam de poder trocar mensagens. A conversa continua guardada.",
            "Desfazer amizade",
            { leaving = null },
        ) { store.act { unfriend(friend.id) } }
    }
}

private fun LazyListScope.incoming(people: List<Person>, store: Store, nav: Nav) {
    if (people.isEmpty()) return
    item { Section("Pedidos de amizade", people.size) }
    items(people, { "recebido-${it.id}" }) { person ->
        Column {
            PersonLine(person, "ver o perfil", { nav.card(person.id) })
            Row(
                Modifier.fillMaxWidth().padding(start = 68.dp, end = 16.dp, bottom = 8.dp),
                Arrangement.spacedBy(8.dp),
            ) {
                FillButton(
                    "Aceitar",
                    Modifier.semantics { contentDescription = "Aceitar ${person.name}" },
                ) { store.act { acceptFriend(person.id) } }
                TextButton(
                    { store.act { dropRequest(person.id) } },
                    Modifier.semantics { contentDescription = "Recusar ${person.name}" },
                ) { Text("Recusar") }
            }
        }
    }
}

@Composable
private fun ConversationLine(conversation: Conversation, times: Times, onOpen: () -> Unit) {
    val person = conversation.person
    val unread = conversation.unread > 0u
    Line(
        person.name,
        subtitle = when {
            conversation.preview.isEmpty() -> "@${person.username}"
            conversation.previewMine -> "Você: ${conversation.preview}"
            else -> conversation.preview
        },
        leading = { Avatar(person) },
        strong = unread,
        onClickLabel = "abrir a conversa",
        onClick = onOpen,
    ) {
        Column(horizontalAlignment = Alignment.End) {
            conversation.atMs?.let {
                Text(
                    times.brief(it),
                    color = if (unread) Colors.text else Colors.muted,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            CountBadge(conversation.unread)
        }
    }
}

private fun LazyListScope.friends(
    people: List<Person>,
    store: Store,
    nav: Nav,
    onUnfriend: (Person) -> Unit,
) {
    if (people.isEmpty()) return
    item { Section("Amigos", people.size) }
    items(people, { "amigo-${it.id}" }) { person ->
        val open = { store.act { nav.chat(openDm(person.id)) } }
        PersonLine(person, "abrir a conversa", open) {
            MoreMenu(
                "Mais ações para ${person.name}",
                "Conversar" to open,
                "Ver perfil" to { nav.card(person.id) },
                "Desfazer amizade" to { onUnfriend(person) },
            )
        }
    }
}

private fun LazyListScope.outgoing(people: List<Person>, store: Store, nav: Nav) {
    if (people.isEmpty()) return
    item { Section("Pedidos enviados", people.size) }
    items(people, { "enviado-${it.id}" }) { person ->
        PersonLine(person, "ver o perfil", { nav.card(person.id) }) {
            TextButton(
                { store.act { dropRequest(person.id) } },
                Modifier.semantics { contentDescription = "Cancelar o pedido para ${person.name}" },
            ) { Text("Cancelar") }
        }
    }
}
