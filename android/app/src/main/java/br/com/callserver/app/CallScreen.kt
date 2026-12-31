package br.com.callserver.app

import android.Manifest
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import uniffi.call_mobile.Call
import uniffi.call_mobile.CallAppInterface
import uniffi.call_mobile.CallPerson
import uniffi.call_mobile.CallPhase
import uniffi.call_mobile.Person
import uniffi.call_mobile.VideoKind

/**
 * Entra numa chamada com o microfone já resolvido: pede a permissão na primeira vez, e entra só
 * ouvindo se a pessoa não deixar.
 */
@Composable
fun rememberJoin(store: Store): (CallAppInterface.() -> Unit) -> Unit {
    val context = LocalContext.current
    var waiting by remember { mutableStateOf<(CallAppInterface.() -> Unit)?>(null) }
    fun go(action: CallAppInterface.() -> Unit) {
        store.app.microphone(context.hasMicrophone())
        store.app.action()
    }
    val permissions = rememberLauncherForActivityResult(RequestMultiplePermissions()) {
        if (!context.hasMicrophone()) {
            store.notice("Sem a permissão do microfone, você ouve mas ninguém ouve você.")
        }
        waiting?.let(::go)
        waiting = null
    }
    return { action ->
        if (context.hasMicrophone()) {
            go(action)
        } else {
            waiting = action
            val wanted = mutableListOf(Manifest.permission.RECORD_AUDIO)
            // O aviso da chamada na barra do Android também precisa de um sim.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                wanted += Manifest.permission.POST_NOTIFICATIONS
            }
            permissions.launch(wanted.toTypedArray())
        }
    }
}

/** A tela da chamada: quem está nela e os botões, embaixo, ao alcance do polegar. */
@Composable
fun CallScreen(store: Store, line: PhoneLine, nav: Nav) {
    val snapshot by store.call.collectAsStateWithLifecycle()
    val call = snapshot ?: return
    var adjusting by remember { mutableStateOf(false) }
    var full by rememberSaveable { mutableStateOf(false) }
    val floating by store.floating.collectAsStateWithLifecycle()
    val stage = rememberStage(store, call)
    if (stage == null) full = false
    if (stage != null && (full || floating)) {
        FullVideo(store, stage.shown, stage.title, floating, adjusting, { full = false }) {
            StageButtons(store, stage, adjusting) { adjusting = it }
        }
        return
    }
    val videos = rememberVideos(store) { shown, whole ->
        store.watching.value = shown
        full = whole
    }
    Screen({ Title(call.title) }, nav::back) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            CallStatus(call, line)
            if (stage != null) {
                StageVideo(store, stage, { full = true }, adjusting) { adjusting = it }
            }
            if (call.phase == CallPhase.OUTGOING || call.people.isEmpty()) {
                Column(
                    Modifier.weight(1f).fillMaxWidth(),
                    Arrangement.Center,
                    Alignment.CenterHorizontally,
                ) { call.person?.let { Avatar(it, 112.dp, marked = false) } }
            } else {
                CallPeople(store, nav, call, stage?.shown, videos, Modifier.weight(1f))
            }
            CallControls(store, line, call)
        }
    }
}

/** O vídeo em destaque, de quem ele é, e o nome para mostrar. */
private class Stage(val shown: Shown, val person: CallPerson, val title: String)

/** O destaque só vale enquanto a pessoa ainda mostra aquilo. */
@Composable
private fun rememberStage(store: Store, call: Call): Stage? {
    val shown by store.watching.collectAsStateWithLifecycle()
    val person = call.people.find { it.id == shown?.user }
    val on = when (shown?.kind) {
        VideoKind.SCREEN -> person?.screen
        VideoKind.CAMERA -> person?.camera
        null -> null
    } == true
    // Numa queda a lista some por um instante, e a imagem volta com ela.
    val over = !on && call.phase == CallPhase.LIVE
    LaunchedEffect(over) { if (over) store.watching.value = null }
    DisposableEffect(on) {
        store.looking.value = on
        onDispose { store.looking.value = false }
    }
    val now = shown?.takeIf { on } ?: return null
    if (person == null) return null
    val what = if (now.kind == VideoKind.SCREEN) "Tela" else "Câmera"
    return Stage(now, person, "$what de ${person.name}")
}

/** Se os vídeos podem abrir já, e como abrir um: nos dados móveis, pergunta antes. */
private class Videos(val allowed: Boolean, val open: (Shown, whole: Boolean) -> Unit)

@Composable
private fun rememberVideos(store: Store, open: (Shown, Boolean) -> Unit): Videos {
    val metered by meteredNetwork()
    val always by store.watch { videoOnMobile() }
    val once by store.mobileVideo.collectAsStateWithLifecycle()
    val allowed = !metered || always || once
    var asking by remember { mutableStateOf<Pair<Shown, Boolean>?>(null) }
    asking?.let { (shown, whole) ->
        MobileDataDialog({ asking = null }) { forever ->
            asking = null
            store.mobileVideo.value = true
            if (forever) store.app.setVideoOnMobile(true)
            // As câmeras já abrem no lugar delas; a tela é uma escolha à parte.
            if (shown.kind == VideoKind.SCREEN) open(shown, whole)
        }
    }
    return Videos(allowed) { shown, whole ->
        if (allowed) open(shown, whole) else asking = shown to whole
    }
}

/** A imagem em destaque, no alto. Um toque a leva para a tela inteira. */
@Composable
private fun StageVideo(
    store: Store,
    stage: Stage,
    onFull: () -> Unit,
    adjusting: Boolean,
    onAdjust: (Boolean) -> Unit,
) = Column {
    val window = LocalWindowInfo.current.containerDpSize
    // Deitado, sobra pouca altura: o que está embaixo, com o Sair, precisa caber.
    val most = window.height * if (window.width > window.height) 0.3f else 0.45f
    VideoBox(
        store, stage.shown,
        Modifier.floatsFrom(store).fillMaxWidth().height(min(window.width * 9 / 16, most))
            .clickable(onClickLabel = "ver na tela inteira", onClick = onFull)
            .semantics { contentDescription = stage.title },
    )
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(stage.title, Modifier.weight(1f), Colors.muted, maxLines = 1)
        GlyphButton(R.drawable.ic_full, "Ver na tela inteira", onClick = onFull)
        StageButtons(store, stage, adjusting, onAdjust)
    }
}

/** O que se faz com o vídeo em destaque, na chamada e na tela cheia. */
@Composable
private fun StageButtons(
    store: Store,
    stage: Stage,
    adjusting: Boolean,
    onAdjust: (Boolean) -> Unit,
) {
    Box {
        GlyphButton(R.drawable.ic_speaker, "Ajustar o volume") { onAdjust(true) }
        VolumeMenu(store.app, stage.person, adjusting) { onAdjust(false) }
    }
    TextButton({ store.watching.value = null }) {
        Text("Parar", Modifier.semantics { contentDescription = "Parar de assistir" })
    }
}

/** As telas para assistir, as câmeras, e depois quem só fala. */
@Composable
private fun CallPeople(
    store: Store,
    nav: Nav,
    call: Call,
    stage: Shown?,
    videos: Videos,
    modifier: Modifier,
) {
    val screens = call.people.filter { it.screen && Shown(it.id, VideoKind.SCREEN) != stage }
    // A que está em destaque não se decodifica duas vezes.
    val (cameras, others) = call.people.partition {
        it.camera && Shown(it.id, VideoKind.CAMERA) != stage
    }
    // Uma câmera sozinha usa a largura toda. Só as linhas à vista recebem vídeo.
    LazyVerticalGrid(GridCells.Fixed(if (cameras.size > 1) 2 else 1), modifier) {
        items(screens, { "tela/${it.id}" }, { GridItemSpan(maxLineSpan) }) { person ->
            Line(
                "${person.name} está mostrando a tela",
                leading = { Glyph(R.drawable.ic_screen, null, Colors.speaking) },
                onClickLabel = "assistir",
                onClick = { videos.open(Shown(person.id, VideoKind.SCREEN), false) },
            ) { Text("Assistir", color = Colors.accentText) }
        }
        items(cameras, { "camera/${it.id}" }) { person ->
            if (person.me) {
                SelfTile(person)
            } else {
                CameraTile(store, person, videos)
            }
        }
        items(others, { it.id }, { GridItemSpan(maxLineSpan) }) { person ->
            CallPersonLine(store.app, person) { nav.card(person.id) }
        }
    }
}

/** A sua câmera, para você se ver. */
@Composable
private fun SelfTile(person: CallPerson) = CameraFrame(
    person, Modifier.semantics { contentDescription = "Sua câmera" },
) {
    val camera = LocalSelfCamera.current ?: return@CameraFrame
    SelfVideo(camera, Modifier.fillMaxSize())
    GlyphButton(
        R.drawable.ic_flip, "Trocar de câmera",
        Modifier.align(Alignment.TopEnd).background(Color.Black.copy(alpha = 0.6f), CircleShape),
        onClick = camera::flip,
    )
}

/** A câmera de alguém. Um toque a põe na tela inteira; segurar ajusta o volume. */
@Composable
private fun CameraTile(store: Store, person: CallPerson, videos: Videos) = Box {
    val shown = Shown(person.id, VideoKind.CAMERA)
    var adjusting by remember { mutableStateOf(false) }
    CameraFrame(
        person,
        Modifier.combinedClickable(
            onClickLabel = if (videos.allowed) "ver na tela inteira" else "ver a câmera",
            onLongClickLabel = "ajustar o volume",
            onLongClick = { adjusting = true },
        ) { videos.open(shown, true) }
            .semantics { contentDescription = "Câmera de ${person.name}, ${person.state()}".tidy() },
    ) {
        if (videos.allowed) {
            VideoBox(store, shown, Modifier.fillMaxSize())
        } else {
            Avatar(person.id, person.initials, person.photo)
        }
    }
    VolumeMenu(store.app, person, adjusting) { adjusting = false }
}

/** O quadro de uma câmera, com o nome no canto e o anel de quem fala. */
@Composable
private fun CameraFrame(
    person: CallPerson,
    modifier: Modifier,
    picture: @Composable BoxScope.() -> Unit,
) {
    val ring = if (person.speaking) Colors.speaking else Color.Transparent
    Box(
        Modifier.padding(4.dp).border(3.dp, ring).padding(3.dp).fillMaxWidth()
            .aspectRatio(16f / 9f).background(Color.Black).then(modifier),
        Alignment.Center,
    ) {
        OnVideo {
            picture()
            Row(
                Modifier.align(Alignment.BottomStart).background(Color.Black.copy(alpha = 0.6f))
                    .padding(horizontal = 8.dp, vertical = 2.dp),
                Arrangement.spacedBy(4.dp),
                Alignment.CenterVertically,
            ) {
                Text(
                    if (person.me) "Você" else person.name,
                    maxLines = 1, overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.labelMedium,
                )
                StateGlyph(person)
            }
        }
    }
}

@Composable
private fun CallStatus(call: Call, line: PhoneLine) = Row(
    Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
    verticalAlignment = Alignment.CenterVertically,
) {
    val live = call.phase == CallPhase.LIVE
    Text(
        listOfNotNull(call.status(), clock(call)).joinToString(" · "),
        Modifier.weight(1f).semantics { if (!live) liveRegion = LiveRegionMode.Polite },
        color = if (live) Colors.muted else Colors.warning,
    )
    if (call.phase == CallPhase.HELD) TextButton(line::resume) { Text("Voltar") }
}

/** Há quanto tempo a chamada está em andamento, contando. */
@Composable
private fun clock(call: Call): String? {
    val since = call.sinceMs?.takeIf { call.phase == CallPhase.LIVE } ?: return null
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(since) {
        while (true) {
            now = System.currentTimeMillis()
            // Vira junto com o segundo, e não um pouco depois de cada vez.
            delay(1_000 - Math.floorMod(now - since, 1_000L))
        }
    }
    return callTime(now - since)
}

/** 65 s viram "1:05", e uma hora e pouco, "1:02:03". */
fun callTime(ms: Long): String {
    val seconds = (ms / 1_000).coerceAtLeast(0)
    val (hours, minutes) = seconds / 3_600 to seconds / 60 % 60
    val end = "%02d".format(seconds % 60)
    return if (hours > 0) "$hours:%02d:$end".format(minutes) else "$minutes:$end"
}

@Composable
private fun CallPersonLine(app: CallAppInterface, person: CallPerson, onCard: () -> Unit) {
    var adjusting by remember { mutableStateOf(false) }
    Line(
        if (person.me) "${person.name} (você)" else person.name,
        Modifier.semantics { contentDescription = "${person.name}, ${person.state()}".tidy() },
        subtitle = listOfNotNull(
            "Ausente".takeIf { person.away },
            "Volume ${person.volume}%".takeIf { person.volume != 100u && !person.me },
        ).joinToString(" · ").ifEmpty { null },
        leading = {
            // O anel verde de quem fala é o sinal mais importante daqui.
            val ring = if (person.speaking) Colors.speaking else Color.Transparent
            Box(Modifier.border(3.dp, ring, RoundedCornerShape(13.dp)).padding(5.dp)) {
                CardAvatar(person.name, onCard) {
                    Avatar(person.id, person.initials, person.photo)
                }
            }
        },
        onClickLabel = "ajustar o volume",
        onClick = { adjusting = true }.takeUnless { person.me },
    ) {
        StateGlyph(person)
        if (!person.me) {
            Box {
                Text("Volume", color = Colors.accentText)
                VolumeMenu(app, person, adjusting) { adjusting = false }
            }
        }
    }
}

/** O que o anel e os ícones dizem, para quem ouve a tela. */
private fun CallPerson.state() = listOfNotNull(
    "falando".takeIf { speaking },
    "ausente".takeIf { away },
    "sem ouvir".takeIf { deafened },
    "microfone desligado".takeIf { muted && !deafened },
).joinToString()

private fun String.tidy() = trimEnd(',', ' ')

@Composable
private fun StateGlyph(person: CallPerson) = when {
    // Diz mais que o mudo, que vem junto.
    person.away -> Glyph(R.drawable.ic_away, null, Colors.warning)
    person.deafened -> Glyph(R.drawable.ic_speaker_off, null, Colors.danger)
    person.muted -> Glyph(R.drawable.ic_mic_off, null, Colors.danger)
    person.speaking -> Glyph(R.drawable.ic_wave, null, Colors.speaking)
    else -> {}
}

@Composable
private fun CallControls(store: Store, line: PhoneLine, call: Call) = Row(
    Modifier.fillMaxWidth().padding(4.dp, 16.dp),
) {
    val each = Modifier.weight(1f)
    CameraButton(store, call, each)
    RoundButton(
        if (call.muted) R.drawable.ic_mic_off else R.drawable.ic_mic,
        "Microfone",
        each,
        if (call.muted) "Ligar o microfone" else "Desligar o microfone",
        if (call.muted) Tone.Off else Tone.Neutral,
        onClick = store.app::toggleMute,
    )
    RoundButton(
        if (call.deafened) R.drawable.ic_speaker_off else R.drawable.ic_voice,
        "Ouvir",
        each,
        if (call.deafened) "Voltar a ouvir" else "Parar de ouvir",
        if (call.deafened) Tone.Off else Tone.Neutral,
        onClick = store.app::toggleDeaf,
    )
    OutletButton(line, each)
    RoundButton(
        R.drawable.ic_hangup, "Sair", each, "Sair da chamada", Tone.Danger,
        onClick = store.app::hangUp,
    )
}

/** Liga e desliga a sua câmera; na primeira vez, o Android pergunta se pode. */
@Composable
private fun CameraButton(store: Store, call: Call, modifier: Modifier) {
    val context = LocalContext.current
    val permission = rememberLauncherForActivityResult(RequestPermission()) { allowed ->
        if (allowed) {
            store.app.setCamera(true)
        } else {
            store.notice("Sem a permissão da câmera, ela não liga.")
        }
    }
    val on = call.people.any { it.me && it.camera }
    RoundButton(
        R.drawable.ic_camera, "Câmera", modifier,
        if (on) "Desligar a câmera" else "Ligar a câmera",
        tone = if (on) Tone.On else Tone.Neutral,
    ) {
        when {
            on -> store.app.setCamera(false)
            context.hasCamera() -> store.app.setCamera(true)
            else -> permission.launch(Manifest.permission.CAMERA)
        }
    }
}

/** Entre ouvido e alto-falante, um toque troca; com um fone na conta, abre a lista. */
@Composable
private fun OutletButton(line: PhoneLine, modifier: Modifier) {
    val outlets by line.outputs.collectAsStateWithLifecycle()
    val current = outlets.current ?: return
    var choosing by remember { mutableStateOf(false) }
    Box(modifier) {
        RoundButton(current.kind.icon, current.name, Modifier.fillMaxWidth(), "Som por: ${current.name}. Trocar") {
            val others = outlets.all - current
            if (others.size == 1) line.pick(others.single()) else choosing = true
        }
        DropdownMenu(choosing, { choosing = false }) {
            for (outlet in outlets.all) {
                DropdownMenuItem(
                    { Text(outlet.name) },
                    {
                        choosing = false
                        line.pick(outlet)
                    },
                    leadingIcon = { Glyph(outlet.kind.icon, null) },
                )
            }
        }
    }
}

/** O papel de um botão da chamada. */
private enum class Tone {
    /** A ação principal da tela. */
    Main,
    Neutral,
    /** Sair ou recusar. */
    Danger,
    /** Ligado agora, como a câmera no ar: as cores do neutro, trocadas. */
    On,
    /** Desligado por você: só o contorno, para não competir com o Sair. */
    Off,
}

/** Um botão grande, com o nome embaixo. */
@Composable
private fun RoundButton(
    @DrawableRes icon: Int,
    label: String,
    modifier: Modifier,
    action: String,
    tone: Tone = Tone.Neutral,
    onClick: () -> Unit,
) = Column(
    modifier,
    Arrangement.spacedBy(6.dp),
    Alignment.CenterHorizontally,
) {
    val (fill, ink) = when (tone) {
        Tone.Main -> Colors.accent to Colors.onAccent
        Tone.Neutral -> Colors.raised to Colors.text
        Tone.Danger -> Colors.dangerFill to Colors.onDanger
        Tone.On -> Colors.text to Colors.background
        Tone.Off -> Color.Transparent to Colors.danger
    }
    FilledIconButton(
        onClick,
        Modifier.size(64.dp).border(1.5.dp, if (tone == Tone.Off) ink else fill, BIG_CORNER),
        shape = BIG_CORNER,
        colors = IconButtonDefaults.filledIconButtonColors(fill),
    ) { Glyph(icon, action, ink) }
    Text(
        label,
        // Quem lê a tela já ouviu o botão.
        Modifier.clearAndSetSemantics {},
        color = Colors.muted,
        style = MaterialTheme.typography.labelMedium,
        textAlign = TextAlign.Center,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

/**
 * O volume da voz de alguém e, se a pessoa mostra a tela, o do som dela, num menu junto de onde se
 * tocou. O som muda enquanto se arrasta.
 */
@Composable
private fun VolumeMenu(
    app: CallAppInterface,
    person: CallPerson,
    open: Boolean,
    onDismiss: () -> Unit,
) = DropdownMenu(open, onDismiss) {
    val setVoice = { volume: UInt -> app.setVolume(person.id, volume) }
    val setScreen = { volume: UInt -> app.setScreenVolume(person.id, volume) }
    Column(Modifier.width(280.dp).padding(horizontal = 16.dp, vertical = 8.dp)) {
        Text(
            "Volume de ${person.name}",
            Modifier.padding(bottom = 8.dp),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.titleMedium,
        )
        VolumeSlider("Voz", person.volume, setVoice)
        when {
            person.screenSound -> VolumeSlider("Transmissão", person.screenVolume, setScreen)
            person.screen -> Text("A transmissão está sem som.", color = Colors.muted)
        }
        TextButton(
            {
                setVoice(100u)
                if (person.screenSound) setScreen(100u)
            },
            Modifier.align(Alignment.End),
        ) { Text("Voltar a 100%") }
    }
}

@Composable
private fun VolumeSlider(label: String, volume: UInt, onChange: (UInt) -> Unit) = Column {
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
        Text(label)
        Text("$volume%")
    }
    Slider(
        volume.toFloat(),
        { onChange(it.roundToInt().toUInt()) },
        Modifier.semantics { contentDescription = "Volume: $label" },
        valueRange = 0f..200f,
        // De 10 em 10: dá para voltar aos 100% certinhos com o dedo.
        steps = 19,
    )
}

/** Em qualquer outra tela, a faixa que volta para a chamada. */
@Composable
fun CallBar(store: Store, call: Call, onOpen: () -> Unit) = Surface(color = Colors.raised) {
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 48.dp)
            .clickable(onClickLabel = "abrir a chamada", onClick = onOpen)
            .padding(start = 16.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        val live = call.phase == CallPhase.LIVE
        Box(Modifier.size(10.dp).background(if (live) Colors.speaking else Colors.warning, CircleShape))
        val detail = if (live) clock(call) else call.status()
        Text(
            listOfNotNull(call.title, detail).joinToString(" · "),
            Modifier.weight(1f),
            color = if (live) Colors.text else Colors.warning,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        GlyphButton(
            if (call.muted) R.drawable.ic_mic_off else R.drawable.ic_mic,
            if (call.muted) "Ligar o microfone" else "Desligar o microfone",
            tint = if (call.muted) Colors.danger else Colors.text,
            onClick = store.app::toggleMute,
        )
        GlyphButton(
            R.drawable.ic_hangup, "Sair da chamada", tint = Colors.danger,
            onClick = store.app::hangUp,
        )
    }
}

/** Alguém liga: por cima de tudo, até a pessoa responder. */
@Composable
fun RingingScreen(caller: Person, leaves: Call?, onDecline: () -> Unit, onAnswer: () -> Unit) {
    // O voltar não recusa por engano.
    BackHandler {}
    Surface(Modifier.fillMaxSize(), color = Colors.panel) {
        Column(
            Modifier.safeDrawingPadding().padding(32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.weight(1f),
                Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
                Alignment.CenterHorizontally,
            ) {
                Avatar(caller, 112.dp, marked = false)
                Text(
                    caller.name,
                    style = MaterialTheme.typography.headlineMedium,
                    textAlign = TextAlign.Center,
                )
                Text("Ligando para você", color = Colors.muted)
                if (leaves != null) {
                    Text(
                        "Se atender, você sai de ${leaves.title}.",
                        color = Colors.muted,
                        textAlign = TextAlign.Center,
                    )
                }
            }
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly) {
                RoundButton(
                    R.drawable.ic_hangup, "Recusar", Modifier, "Recusar", Tone.Danger,
                    onClick = onDecline,
                )
                RoundButton(
                    R.drawable.ic_call, "Atender", Modifier, "Atender", Tone.Main,
                    onClick = onAnswer,
                )
            }
        }
    }
}
