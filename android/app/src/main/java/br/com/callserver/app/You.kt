package br.com.callserver.app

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
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import uniffi.call_mobile.Home

/** A conta e o app. */
@Composable
fun YouScreen(store: Store, nav: Nav, home: Home) {
    var leaving by remember { mutableStateOf(false) }
    Screen({ Title("Você") }, bottomBar = { TabBar(nav, home) }) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState())) {
            ConnectionBar(home.connection, store.app::networkChanged)
            Row(
                Modifier.fillMaxWidth().padding(16.dp),
                Arrangement.spacedBy(16.dp),
                Alignment.CenterVertically,
            ) {
                Avatar(home.me.initials, home.me.online, 64.dp)
                Column {
                    Text(home.me.name, style = MaterialTheme.typography.titleLarge)
                    Text("@${home.me.username}", color = Colors.muted)
                }
            }
            HorizontalDivider()
            Line("Versão", subtitle = BuildConfig.VERSION_NAME)
            Line(
                "Chamadas e avisos",
                subtitle = "Chegam nas próximas versões do app",
                subtitleLines = 3,
            )
            OutlinedButton(
                { leaving = true },
                Modifier.fillMaxWidth().padding(16.dp).heightIn(min = 48.dp),
            ) { Text("Sair da conta", color = Colors.dangerText) }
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
