package br.com.callserver.app

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import uniffi.call_mobile.Friendship
import uniffi.call_mobile.GuildMember
import uniffi.call_mobile.Home
import uniffi.call_mobile.TextChannel
import uniffi.call_mobile.VoiceChannel

@Composable
fun GuildsScreen(store: Store, nav: Nav, home: Home) {
    Screen(
        { Title("Grupos") },
        actions = { GlyphButton(R.drawable.ic_add, "Entrar com um convite") { nav.join() } },
        bottomBar = { TabBar(store, nav, home) },
    ) { padding ->
        Column(Modifier.padding(padding)) {
            ConnectionBar(home.connection, store.app::networkChanged)
            LazyColumn(Modifier.fillMaxSize()) {
                if (home.guilds.isEmpty()) {
                    item {
                        Empty(
                            "Nenhum grupo ainda",
                            "Peça um código de convite a quem já está em um.",
                        ) { FillButton("Entrar com um convite") { nav.join() } }
                    }
                }
                items(home.guilds, { it.id }) { guild ->
                    Line(
                        guild.name,
                        leading = { Avatar(null, guild.initials) },
                        strong = guild.unread,
                        onClickLabel = "abrir o grupo",
                        onClick = { nav.guild(guild.id) },
                    ) { if (guild.unread) NewDot() }
                }
            }
        }
    }
}

@Composable
private fun NewDot() = Box(
    Modifier.size(10.dp).background(Colors.accent, CircleShape)
        .semantics { contentDescription = "mensagens novas" },
)

/** As salas e os canais de um grupo. */
@Composable
fun GuildScreen(
    store: Store,
    nav: Nav,
    id: String,
    home: Home,
    onVoice: (channel: String) -> Unit,
) {
    // As salas mostram quem está nelas pelo nome.
    LaunchedEffect(id) { store.app.visitGuild(id) }
    val snapshot by store.watch(id) { guild(id) }
    var leaving by remember { mutableStateOf(false) }
    val guild = snapshot
    if (guild == null) {
        Gone("Este grupo não está mais na sua lista.", nav)
        return
    }
    Screen(
        { Title(guild.name) },
        nav::back,
        actions = {
            GlyphButton(R.drawable.ic_people, "Membros") { nav.members(id) }
            if (!guild.mine) {
                MoreMenu("Mais ações do grupo", "Sair do grupo" to { leaving = true })
            }
        },
    ) { padding ->
        Column(Modifier.padding(padding)) {
            ConnectionBar(home.connection, store.app::networkChanged)
            if (!guild.loaded) {
                Centered { CircularProgressIndicator() }
                return@Column
            }
            LazyColumn(Modifier.fillMaxSize()) {
                if (guild.voice.isNotEmpty()) item { Section("Salas") }
                items(guild.voice, { it.id }) { VoiceLine(it) { onVoice(it.id) } }
                if (guild.text.isNotEmpty()) item { Section("Canais") }
                items(guild.text, { it.id }) { TextLine(it) { nav.chat(it.id) } }
            }
        }
    }
    if (leaving) {
        Confirm(
            "Sair de ${guild.name}?",
            "Para voltar, você vai precisar de um convite novo.",
            "Sair do grupo",
            { leaving = false },
        ) {
            store.act {
                leaveGuild(id)
                nav.show(Tab.Guilds)
            }
        }
    }
}

@Composable
private fun TextLine(channel: TextChannel, onOpen: () -> Unit) = Line(
    channel.name,
    leading = { Glyph(R.drawable.ic_hash, null, Colors.muted) },
    strong = channel.unread,
    onClickLabel = "abrir o canal",
    onClick = onOpen,
) { if (channel.unread) NewDot() }

@Composable
private fun VoiceLine(channel: VoiceChannel, onClick: () -> Unit) = Line(
    channel.name,
    subtitle = channel.people.joinToString(", ").ifEmpty { null },
    leading = {
        Glyph(
            R.drawable.ic_room, "sala",
            if (channel.people.isEmpty()) Colors.muted else Colors.speaking,
        )
    },
    onClickLabel = "entrar na sala",
    onClick = onClick,
)

@Composable
fun MembersScreen(store: Store, nav: Nav, id: String) {
    LaunchedEffect(id) { store.app.visitGuild(id) }
    val snapshot by store.watch(id) { guild(id) }
    val guild = snapshot
    if (guild == null) {
        Gone("Este grupo não está mais na sua lista.", nav)
        return
    }
    val (online, offline) = guild.members.partition { it.person.online }
    Screen({ Title("Membros") }, nav::back) { padding ->
        LazyColumn(Modifier.fillMaxSize().padding(padding)) {
            if (guild.members.isEmpty()) {
                item { Empty("Carregando os membros…", "") }
            }
            for ((title, people) in listOf("Online" to online, "Offline" to offline)) {
                if (people.isEmpty()) continue
                item { Section(title, people.size) }
                items(people, { it.person.id }) { MemberLine(it, id, store, nav) }
            }
        }
    }
}

@Composable
private fun MemberLine(member: GuildMember, guild: String, store: Store, nav: Nav) {
    val person = member.person
    val detail = listOfNotNull(
        member.role,
        when (member.friendship) {
            Friendship.MYSELF -> "você"
            Friendship.OUTGOING -> "pedido enviado"
            Friendship.INCOMING -> "quer ser seu amigo"
            Friendship.FRIEND, Friendship.STRANGER -> null
        },
    ).joinToString(" · ").ifEmpty { null }
    PersonLine(person, "ver o perfil", { nav.card(person.id, guild) }, detail) {
        when (member.friendship) {
            Friendship.FRIEND -> GlyphButton(R.drawable.ic_chat, "Conversar com ${person.name}") {
                store.act { nav.chat(openDm(person.id)) }
            }

            Friendship.STRANGER -> GlyphButton(
                R.drawable.ic_add_person, "Adicionar ${person.name} como amigo",
            ) {
                store.act { addFriend(person.username) }
            }

            Friendship.INCOMING -> TextButton({ store.act { acceptFriend(person.id) } }) {
                Text("Aceitar")
            }

            Friendship.MYSELF, Friendship.OUTGOING -> {}
        }
    }
}

/** O que estava aberto deixou de existir enquanto o app estava fechado ou em outra tela. */
@Composable
fun Gone(text: String, nav: Nav) = Screen({}, nav::back) { padding ->
    Column(Modifier.padding(padding)) {
        Empty("Não está mais aqui", text) { FillButton("Voltar", onClick = nav::back) }
    }
}
