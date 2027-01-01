package br.com.callserver.app

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.unit.dp
import uniffi.call_mobile.Home

/** Quem tira o eco e o ruído da sua voz. O do celular costuma bastar, mas varia com o modelo. */
@Composable
private fun CleaningLine(store: Store) {
    val own by store.watch { ownCleaning() }
    Line(
        "Tirar o eco pelo Call",
        Modifier.semantics { toggleableState = ToggleableState(own) },
        subtitle = "Ligue se os outros ouvirem eco ou a sua voz sair cortada. Gasta mais bateria.",
        subtitleLines = 3,
        onClick = { store.app.setOwnCleaning(!own) },
    ) { Switch(own, null) }
}

/** A conta e o app. */
@Composable
fun YouScreen(store: Store, nav: Nav, home: Home) {
    var leaving by remember { mutableStateOf(false) }
    Screen({ Title("Você") }, bottomBar = { TabBar(store, nav, home) }) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState())) {
            ConnectionBar(home.connection, store.app::networkChanged)
            Row(
                Modifier.fillMaxWidth()
                    .clickable(onClickLabel = "ver o seu perfil") { nav.card(home.me.id) }
                    .padding(16.dp),
                Arrangement.spacedBy(16.dp),
                Alignment.CenterVertically,
            ) {
                Avatar(home.me, 64.dp)
                Column {
                    Text(home.me.name, style = MaterialTheme.typography.titleLarge)
                    Text("@${home.me.username}", color = Colors.muted)
                }
            }
            HorizontalDivider()
            Line(
                "Status",
                subtitle = home.me.status.label,
                onClickLabel = "mudar",
                onClick = { nav.status = true },
            ) { StatusMark(home.me.status, 16.dp) }
            Line(
                "Perfil",
                subtitle = "Foto, banner, sobre você e jogos",
                onClickLabel = "editar",
                onClick = nav::profile,
            )
            Line(
                "Conta",
                subtitle = "Nomes, e-mail, senha e aparelhos",
                onClickLabel = "abrir",
                onClick = nav::account,
            )
            VersionLine(store.updater)
            CleaningLine(store)
            Line(
                "Avisos com o app fechado",
                subtitle = "Chegam nas próximas versões. Por enquanto, o Call só toca aberto.",
                subtitleLines = 3,
            )
            OutlinedButton(
                { leaving = true },
                Modifier.fillMaxWidth().padding(16.dp).heightIn(min = 48.dp),
                shape = CORNER,
            ) { Text("Sair da conta", color = Colors.danger) }
        }
    }
    if (leaving) {
        Confirm(
            "Sair da conta?",
            "As conversas somem deste celular e continuam na sua conta.",
            "Sair",
            { leaving = false },
        ) { store.act { logout() } }
    }
}
