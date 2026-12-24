package br.com.callserver.app

import android.Manifest
import android.os.Build
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.RequestMultiplePermissions
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.AlertDialog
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import uniffi.call_mobile.Call
import uniffi.call_mobile.CallAppInterface
import uniffi.call_mobile.CallPerson
import uniffi.call_mobile.CallPhase
import uniffi.call_mobile.Person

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
    var adjusting by remember { mutableStateOf<String?>(null) }
    Screen({ Title(call.title) }, nav::back) { padding ->
        Column(Modifier.fillMaxSize().padding(padding)) {
            CallStatus(call, line)
            if (call.phase == CallPhase.OUTGOING || call.people.isEmpty()) {
                Column(
                    Modifier.weight(1f).fillMaxWidth(),
                    Arrangement.Center,
                    Alignment.CenterHorizontally,
                ) { call.person?.let { Avatar(it.initials, size = 112.dp) } }
            } else {
                LazyColumn(Modifier.weight(1f)) {
                    items(call.people, { it.id }) { person ->
                        CallPersonLine(person) { adjusting = person.id }
                    }
                }
            }
            CallControls(store, line, call)
        }
    }
    call.people.find { it.id == adjusting }?.let { person ->
        VolumeDialog(person, { adjusting = null }) { store.app.setVolume(person.id, it) }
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
private fun CallPersonLine(person: CallPerson, onVolume: () -> Unit) {
    val state = listOfNotNull(
        "falando".takeIf { person.speaking },
        "sem ouvir".takeIf { person.deafened },
        "microfone desligado".takeIf { person.muted && !person.deafened },
    ).joinToString()
    Line(
        if (person.me) "${person.name} (você)" else person.name,
        Modifier.semantics { contentDescription = "${person.name}, $state".trimEnd(',', ' ') },
        subtitle = "Volume ${person.volume}%".takeIf { person.volume != 100u && !person.me },
        leading = {
            // O anel verde de quem fala é o sinal mais importante daqui.
            val ring = if (person.speaking) Colors.call else Color.Transparent
            Box(Modifier.border(3.dp, ring, CircleShape).padding(5.dp)) { Avatar(person.initials) }
        },
        onClickLabel = "ajustar o volume",
        onClick = onVolume.takeUnless { person.me },
    ) {
        when {
            person.deafened -> Glyph(R.drawable.ic_speaker_off, null, Colors.dangerText)
            person.muted -> Glyph(R.drawable.ic_mic_off, null, Colors.dangerText)
        }
    }
}

@Composable
private fun CallControls(store: Store, line: PhoneLine, call: Call) = Row(
    Modifier.fillMaxWidth().padding(8.dp, 16.dp),
    Arrangement.SpaceEvenly,
) {
    RoundButton(
        if (call.muted) R.drawable.ic_mic_off else R.drawable.ic_mic,
        "Microfone",
        if (call.muted) "Ligar o microfone" else "Desligar o microfone",
        off = call.muted,
        onClick = store.app::toggleMute,
    )
    RoundButton(
        if (call.deafened) R.drawable.ic_speaker_off else R.drawable.ic_voice,
        "Ouvir",
        if (call.deafened) "Voltar a ouvir" else "Parar de ouvir",
        off = call.deafened,
        onClick = store.app::toggleDeaf,
    )
    OutletButton(line)
    RoundButton(
        R.drawable.ic_hangup, "Sair", "Sair da chamada", color = Colors.dangerFill,
        onClick = store.app::hangUp,
    )
}

/** Entre ouvido e alto-falante, um toque troca; com um fone na conta, abre a lista. */
@Composable
private fun OutletButton(line: PhoneLine) {
    val outlets by line.outputs.collectAsStateWithLifecycle()
    val current = outlets.current ?: return
    var choosing by remember { mutableStateOf(false) }
    Box {
        RoundButton(current.kind.icon, current.name, "Som por: ${current.name}. Trocar") {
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

/** Um botão grande e redondo, com o nome embaixo. `off`: o que ele controla está desligado. */
@Composable
private fun RoundButton(
    @DrawableRes icon: Int,
    label: String,
    action: String,
    off: Boolean = false,
    color: Color = Colors.high,
    onClick: () -> Unit,
) = Column(
    Modifier.widthIn(max = 84.dp),
    Arrangement.spacedBy(6.dp),
    Alignment.CenterHorizontally,
) {
    FilledIconButton(
        onClick,
        Modifier.size(64.dp),
        colors = IconButtonDefaults.filledIconButtonColors(
            if (off) Colors.onFill else color,
        ),
    ) { Glyph(icon, action, if (off) Colors.float else Colors.onFill) }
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

@Composable
private fun VolumeDialog(person: CallPerson, onDismiss: () -> Unit, onChange: (UInt) -> Unit) {
    var volume by remember(person.id) { mutableFloatStateOf(person.volume.toFloat()) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Volume de ${person.name}") },
        text = {
            Column {
                Text("${volume.roundToInt()}%")
                Slider(
                    volume,
                    { volume = it },
                    Modifier.semantics { contentDescription = "volume" },
                    onValueChangeFinished = { onChange(volume.roundToInt().toUInt()) },
                    valueRange = 0f..200f,
                    // De 10 em 10: dá para voltar aos 100% certinhos com o dedo.
                    steps = 19,
                )
            }
        },
        confirmButton = { TextButton(onDismiss) { Text("Pronto") } },
        dismissButton = {
            TextButton({
                volume = 100f
                onChange(100u)
            }) { Text("Voltar a 100%") }
        },
    )
}

/** Em qualquer outra tela, a faixa que volta para a chamada. */
@Composable
fun CallBar(store: Store, call: Call, onOpen: () -> Unit) = Surface(color = Colors.float) {
    Row(
        Modifier.fillMaxWidth().statusBarsPadding().heightIn(min = 48.dp)
            .clickable(onClickLabel = "abrir a chamada", onClick = onOpen)
            .padding(start = 16.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        val live = call.phase == CallPhase.LIVE
        Box(Modifier.size(10.dp).background(if (live) Colors.call else Colors.warning, CircleShape))
        val detail = if (live) clock(call) else call.status()
        Text(
            listOfNotNull(call.title, detail).joinToString(" · "),
            Modifier.weight(1f),
            color = if (live) Colors.call else Colors.warning,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        GlyphButton(
            if (call.muted) R.drawable.ic_mic_off else R.drawable.ic_mic,
            if (call.muted) "Ligar o microfone" else "Desligar o microfone",
            tint = if (call.muted) Colors.dangerText else Colors.text,
            onClick = store.app::toggleMute,
        )
        GlyphButton(
            R.drawable.ic_hangup, "Sair da chamada", tint = Colors.dangerText,
            onClick = store.app::hangUp,
        )
    }
}

/** Alguém liga: por cima de tudo, até a pessoa responder. */
@Composable
fun RingingScreen(caller: Person, leaves: Call?, onDecline: () -> Unit, onAnswer: () -> Unit) {
    // O voltar não recusa por engano.
    BackHandler {}
    Surface(Modifier.fillMaxSize(), color = Colors.float) {
        Column(
            Modifier.safeDrawingPadding().padding(32.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(
                Modifier.weight(1f),
                Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
                Alignment.CenterHorizontally,
            ) {
                Avatar(caller.initials, size = 112.dp)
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
                    R.drawable.ic_hangup, "Recusar", "Recusar", color = Colors.dangerFill,
                    onClick = onDecline,
                )
                RoundButton(
                    R.drawable.ic_call, "Atender", "Atender", color = Colors.answer,
                    onClick = onAnswer,
                )
            }
        }
    }
}
