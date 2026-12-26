package br.com.callserver.app

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

/** No pé da tela, só quando há versão nova. `modifier` é a folga do texto até a borda. */
@Composable
fun UpdateBar(updater: Updater, modifier: Modifier = Modifier) {
    val update by updater.state.collectAsStateWithLifecycle()
    var reading by rememberSaveable { mutableStateOf(false) }
    when (val now = update) {
        is Update.Available -> {
            Bar(now.problem ?: "Há uma versão nova do Call: ${now.release.name}", modifier) {
                TextButton({ reading = true }) { Text("Ver") }
            }
            if (reading) {
                News(now.release, { reading = false }) { updater.install(now.release) }
            }
        }
        is Update.NeedsPermission -> AlertDialog(
            onDismissRequest = updater::dismiss,
            title = { Text("Deixe o Call se atualizar") },
            text = {
                Text(
                    "Na próxima tela, ligue \"Permitir desta fonte\" e volte. " +
                        "O Android só pergunta uma vez.",
                )
            },
            confirmButton = { FillButton("Abrir configurações", onClick = updater::askPermission) },
            dismissButton = { TextButton(updater::dismiss) { Text("Agora não") } },
        )
        is Update.Downloading -> Bar("Baixando a versão ${now.release.name}: ${now.percent}%", modifier)
        is Update.Installing -> Bar("Instalando. O Call vai fechar; é só abrir de novo.", modifier)
        Update.Unknown, Update.Checking, Update.Latest, Update.CheckFailed -> Unit
    }
}

@Composable
private fun Bar(
    text: String,
    modifier: Modifier = Modifier,
    action: @Composable () -> Unit = {},
) = Surface(color = Colors.raised) {
    Row(
        modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = 16.dp, end = 4.dp),
        Arrangement.spacedBy(8.dp),
        Alignment.CenterVertically,
    ) {
        Text(
            text,
            Modifier.weight(1f).padding(vertical = 8.dp)
                .semantics { liveRegion = LiveRegionMode.Polite },
            color = Colors.text,
        )
        action()
    }
}

/** As novidades da versão, com o botão de atualizar. */
@Composable
private fun News(release: Release, onDismiss: () -> Unit, onUpdate: () -> Unit) = AlertDialog(
    onDismissRequest = onDismiss,
    title = { Text("Versão ${release.name}") },
    text = {
        Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
            for (item in release.notes.lines().filter(String::isNotBlank)) {
                Text("• " + item.removePrefix("- "))
            }
        }
    },
    confirmButton = {
        FillButton("Atualizar") {
            onDismiss()
            onUpdate()
        }
    },
    dismissButton = { TextButton(onDismiss) { Text("Depois") } },
)

/** A versão instalada, na aba Você, com o botão de procurar outra. */
@Composable
fun VersionLine(updater: Updater?) {
    if (updater == null) {
        Line("Versão", subtitle = "${BuildConfig.VERSION_NAME} (teste)")
        return
    }
    val update by updater.state.collectAsStateWithLifecycle()
    val detail = when (update) {
        Update.Checking -> "procurando…"
        Update.Latest -> "é a mais nova"
        Update.CheckFailed -> "não deu para procurar outra"
        is Update.Available -> "há uma mais nova"
        else -> null
    }
    Line(
        "Versão",
        subtitle = listOfNotNull(BuildConfig.VERSION_NAME, detail).joinToString(" · "),
        subtitleLines = 2,
    ) {
        if (update !is Update.Available) TextButton({ updater.check() }) { Text("Procurar") }
    }
}
