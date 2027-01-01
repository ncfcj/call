package br.com.callserver.app

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.flow.collectLatest
import uniffi.call_mobile.CallAppInterface
import uniffi.call_mobile.Home
import uniffi.call_mobile.Stage

enum class Tab(val label: String, val icon: Int) {
    Conversations("Conversas", R.drawable.ic_chat),
    Guilds("Grupos", R.drawable.ic_guilds),
    You("Você", R.drawable.ic_person),
}

/** Onde a pessoa está: uma aba, e as telas abertas por cima dela. */
class Nav(tab: Int = 0, screens: List<String> = emptyList()) {
    private var index by mutableIntStateOf(tab)
    private val screens = mutableStateListOf(*screens.toTypedArray())

    /** O cartão de perfil aberto por cima da tela. */
    var card by mutableStateOf<CardOf?>(null)

    /** A escolha do seu status está aberta. */
    var status by mutableStateOf(false)

    val tab get() = Tab.entries[index]
    val top get() = screens.lastOrNull()

    /** O voltar daqui ainda é nosso; na primeira aba, ele fecha o app. */
    val canBack get() = screens.isNotEmpty() || index != 0

    fun show(tab: Tab) {
        index = tab.ordinal
        screens.clear()
    }

    fun chat(channel: String) = push("$CHAT$channel")
    fun guild(guild: String) = push("$GUILD$guild")

    /** As imagens de uma mensagem na tela inteira, a partir da de número `index`. */
    fun images(channel: String, message: String, index: Int) =
        push("$IMAGES$channel/$message/$index")

    fun members(guild: String) = push("$MEMBERS$guild")

    fun call() = push(CALL)

    /** A chamada acabou: a tela dela sai, esteja onde estiver. */
    fun endCall() {
        screens.removeAll { it == CALL }
    }

    fun addFriend() = push(ADD_FRIEND)
    fun join() = push(JOIN)
    fun account() = push(ACCOUNT)
    fun profile() = push(PROFILE)

    /** Abre o cartão de alguém; no de um grupo, ele mostra o cargo dela. */
    fun card(user: String, guild: String? = null) {
        card = CardOf(user, guild)
    }

    fun back() {
        if (screens.isEmpty()) index = 0 else screens.removeAt(screens.lastIndex)
    }

    // Um toque duplo não abre a tela duas vezes.
    private fun push(screen: String) {
        if (top != screen) screens += screen
    }

    companion object {
        const val CHAT = "chat/"
        const val GUILD = "servidor/"
        const val IMAGES = "imagens/"
        const val MEMBERS = "membros/"
        const val ADD_FRIEND = "adicionar"
        const val JOIN = "convite"
        const val ACCOUNT = "conta"
        const val PROFILE = "perfil"
        const val CALL = "chamada"

        val Saver = listSaver<Nav, Any>(
            { listOf(it.index) + it.screens },
            { Nav(it.first() as Int, it.drop(1).map(Any::toString)) },
        )
    }
}

@Composable
fun CallUi(store: Store, line: PhoneLine) = CallTheme {
    val stage by store.watch { stage() }
    val notices = remember { SnackbarHostState() }
    LaunchedEffect(store) {
        // O mais novo tira o anterior da frente.
        store.notices.collectLatest { notices.showSnackbar(it) }
    }
    Surface(Modifier.fillMaxSize(), color = Colors.background) {
        Box {
            when (stage) {
                Stage.ENTRANCE -> Outside(store) { EntranceScreen(store) }
                Stage.OPENING -> Outside(store) { OpeningScreen(store) }
                Stage.EMAIL -> Outside(store) { EmailScreen(store) }
                Stage.HOME -> CompositionLocalProvider(LocalPictures provides store.pictures) {
                    HomeScreens(store, line)
                }
            }
            // Acima das abas e da caixa de mensagem.
            SnackbarHost(
                notices,
                Modifier.align(Alignment.BottomCenter).safeDrawingPadding()
                    .padding(bottom = 80.dp),
            )
        }
    }
}

/** Fora da conta não há abas, mas a versão nova pode ser justo a que conserta a entrada. */
@Composable
private fun Outside(store: Store, screen: @Composable () -> Unit) = Column {
    Box(Modifier.weight(1f)) { screen() }
    store.updater?.let { UpdateBar(it, Modifier.navigationBarsPadding()) }
}

@Composable
private fun HomeScreens(store: Store, line: PhoneLine) {
    val nav = rememberSaveable(saver = Nav.Saver) { Nav() }
    val snapshot by store.watch { home() }
    // `null` só no instante em que a conta sai.
    val home = snapshot ?: return
    val call by store.call.collectAsStateWithLifecycle()
    val caller by store.ringing.collectAsStateWithLifecycle()
    val join = rememberJoin(store)
    fun answer() = join {
        acceptCall()
        nav.call()
    }
    LaunchedEffect(call == null) { if (call == null) nav.endCall() }
    val asked by store.asked.collectAsStateWithLifecycle()
    LaunchedEffect(asked) {
        when (asked ?: return@LaunchedEffect) {
            CallAsk.Show -> if (store.call.value != null) nav.call()
            CallAsk.Answer -> if (store.ringing.value != null) answer()
        }
        store.asked.value = null
    }
    BackHandler(nav.canBack) { nav.back() }
    // Cada tela guarda onde a lista estava, para o voltar cair no mesmo lugar.
    val screens = rememberSaveableStateHolder()
    val top = nav.top
    Column {
        val going = call?.takeIf { top != Nav.CALL }
        if (going != null) CallBar(store, going, nav::call)
        // A faixa já cobre a barra de status.
        val inset = if (going != null) WindowInsets.statusBars else WindowInsets(0)
        Box(Modifier.weight(1f).consumeWindowInsets(inset)) {
            screens.SaveableStateProvider(top ?: nav.tab.name) {
                TopScreen(store, line, nav, home, join)
            }
        }
    }
    // Quem liga aparece na frente de tudo.
    nav.card?.takeIf { caller == null }?.let { of ->
        CardSheet(store, nav, of) {
            join {
                placeCall(it)
                nav.call()
            }
        }
    }
    if (nav.status && caller == null) StatusSheet(store, home.me.status) { nav.status = false }
    caller?.let { RingingScreen(it, call, store.app::declineCall, ::answer) }
}

@Composable
private fun TopScreen(
    store: Store,
    line: PhoneLine,
    nav: Nav,
    home: Home,
    join: (CallAppInterface.() -> Unit) -> Unit,
) {
    val top = nav.top
    when {
        top == null -> TabScreen(store, nav, home)
        top == Nav.ADD_FRIEND -> AddFriendScreen(store, nav)
        top == Nav.JOIN -> JoinScreen(store, nav)
        top == Nav.ACCOUNT -> AccountScreen(store, nav, home)
        top == Nav.PROFILE -> ProfileScreen(store, nav, home)
        top == Nav.CALL -> CallScreen(store, line, nav)
        top.startsWith(Nav.CHAT) -> ChatScreen(store, nav, top.removePrefix(Nav.CHAT), home) {
            join {
                placeCall(it)
                nav.call()
            }
        }

        top.startsWith(Nav.IMAGES) -> ImagesScreen(store, nav, top.removePrefix(Nav.IMAGES))

        top.startsWith(Nav.GUILD) -> GuildScreen(store, nav, top.removePrefix(Nav.GUILD), home) {
            join {
                joinVoice(it)
                nav.call()
            }
        }

        else -> MembersScreen(store, nav, top.removePrefix(Nav.MEMBERS))
    }
}

@Composable
private fun TabScreen(store: Store, nav: Nav, home: Home) = when (nav.tab) {
    Tab.Conversations -> ConversationsScreen(store, nav, home)
    Tab.Guilds -> GuildsScreen(store, nav, home)
    Tab.You -> YouScreen(store, nav, home)
}

@Composable
fun TabBar(store: Store, nav: Nav, home: Home) = Column {
    // Atualizar fecha o app, e com ele a chamada.
    val call by store.call.collectAsStateWithLifecycle()
    if (call == null) store.updater?.let { UpdateBar(it) }
    Tabs(nav, home)
}

@Composable
private fun Tabs(nav: Nav, home: Home) = NavigationBar(containerColor = Colors.panel) {
    for (tab in Tab.entries) {
        NavigationBarItem(
            nav.tab == tab,
            { nav.show(tab) },
            icon = {
                BadgedBox({
                    when {
                        tab == Tab.Conversations && home.pending > 0u -> Badge(
                            Modifier.semantics {
                                contentDescription = "${home.pending} para ver"
                            },
                            Colors.accent,
                            Colors.onAccent,
                        ) { Text(if (home.pending > 99u) "99+" else "${home.pending}") }

                        tab == Tab.Guilds && home.guilds.any { it.unread } -> Badge(
                            Modifier.semantics { contentDescription = "mensagens novas" },
                            Colors.accent,
                        )
                    }
                }) {
                    val tint = if (nav.tab == tab) Colors.accentText else Colors.muted
                    Glyph(tab.icon, null, tint)
                }
            },
            label = {
                // Com a letra grande do sistema, cresce só até caber.
                val largest = with(LocalDensity.current) { 15.dp.toSp() }
                val size = if (largest.value < 12f) largest else 12.sp
                Text(tab.label, fontSize = size, softWrap = false, maxLines = 1)
            },
        )
    }
}
