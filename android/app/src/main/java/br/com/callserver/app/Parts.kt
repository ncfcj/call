package br.com.callserver.app

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.widget.Toast
import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.call_mobile.Connection
import uniffi.call_mobile.Person
import uniffi.call_mobile.PictureKind
import uniffi.call_mobile.Status

@Composable
fun Glyph(@DrawableRes icon: Int, label: String?, tint: Color = Colors.text) =
    Icon(painterResource(icon), label, Modifier.size(24.dp), tint)

@Composable
fun GlyphButton(
    @DrawableRes icon: Int,
    label: String,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    tint: Color = Colors.text,
    onClick: () -> Unit,
) = IconButton(onClick, modifier.size(48.dp), enabled) {
    Glyph(icon, label, if (enabled) tint else Colors.muted.copy(alpha = 0.5f))
}

/** O botão de cor cheia: a ação principal da tela, ou a que não se desfaz. */
@Composable
fun FillButton(
    label: String,
    modifier: Modifier = Modifier,
    danger: Boolean = false,
    enabled: Boolean = true,
    onClick: () -> Unit,
) = Button(
    onClick,
    modifier.heightIn(min = 48.dp),
    enabled,
    CORNER,
    if (danger) {
        ButtonDefaults.buttonColors(Colors.dangerFill, Colors.onDanger)
    } else {
        ButtonDefaults.buttonColors(Colors.accent, Colors.onAccent)
    },
) { Text(label) }

/** A moldura das telas: barra em cima, e o conteúdo longe do recorte, das barras e do teclado. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Screen(
    title: @Composable () -> Unit,
    onBack: (() -> Unit)? = null,
    actions: @Composable () -> Unit = {},
    bottomBar: @Composable () -> Unit = {},
    content: @Composable (PaddingValues) -> Unit,
) = Scaffold(
    topBar = {
        TopAppBar(
            title = title,
            navigationIcon = {
                if (onBack != null) GlyphButton(R.drawable.ic_back, "Voltar", onClick = onBack)
            },
            actions = { actions() },
            windowInsets = WindowInsets.safeDrawing.only(
                WindowInsetsSides.Horizontal + WindowInsetsSides.Top,
            ),
            colors = TopAppBarDefaults.topAppBarColors(containerColor = Colors.panel),
        )
    },
    bottomBar = bottomBar,
    contentWindowInsets = WindowInsets.safeDrawing,
    content = content,
)

@Composable
fun Title(text: String) = Text(
    text,
    Modifier.semantics { heading() },
    maxLines = 1,
    overflow = TextOverflow.Ellipsis,
)

@Composable
fun Avatar(person: Person, size: Dp = 40.dp, marked: Boolean = true) = Avatar(
    person.id, person.initials, person.photo, size, person.status.takeIf { marked && person.online },
)

/**
 * A foto num quadrado arredondado, com o status no canto. Sem foto, ou enquanto ela não chega, as
 * iniciais: `id` dá a cor da pessoa; sem ele (um grupo, uma conta apagada), a cor é neutra. Quem lê
 * a tela ouve o nome ao lado.
 */
@Composable
fun Avatar(
    id: String?,
    initials: String,
    photo: String? = null,
    size: Dp = 40.dp,
    status: Status? = null,
) = Box(Modifier.clearAndSetSemantics {}) {
    val shape = if (size > 50.dp) BIG_CORNER else CORNER
    val picture = rememberPicture(PictureKind.PHOTO, photo)
    if (picture != null) {
        Image(
            picture, null, Modifier.size(size).clip(shape),
            contentScale = ContentScale.Crop, filterQuality = FilterQuality.Medium,
        )
    } else {
        val fill = if (id == null) Colors.raised else Colors.person(id)
        Box(Modifier.size(size).background(fill, shape), Alignment.Center) {
            // Do tamanho do quadrado: com a letra grande do sistema, elas não cabem.
            val letter = with(LocalDensity.current) { (size * 0.38f).toSp() }
            Text(
                initials,
                color = if (id == null) Colors.text else Color.White,
                fontSize = letter,
                lineHeight = letter,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
            )
        }
    }
    if (status != null) {
        // O contorno da cor do fundo separa o desenho da foto.
        Box(
            Modifier.align(Alignment.BottomEnd).offset(3.dp, 3.dp)
                .background(Colors.background, CircleShape).padding(2.dp),
        ) { StatusMark(status) }
    }
}

/** Uma linha de lista: tocável, com pelo menos 56 dp de altura. */
@Composable
fun Line(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    leading: @Composable () -> Unit = {},
    subtitleLines: Int = 1,
    strong: Boolean = false,
    onClickLabel: String? = null,
    onClick: (() -> Unit)? = null,
    trailing: @Composable () -> Unit = {},
) {
    val row = Modifier.fillMaxWidth().then(
        if (onClick != null) {
            Modifier.clickable(onClickLabel = onClickLabel, onClick = onClick)
        } else {
            Modifier.semantics(mergeDescendants = true) {}
        },
    )
    Row(
        row.then(modifier).heightIn(min = 56.dp).padding(horizontal = 16.dp, vertical = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        leading()
        Column(Modifier.weight(1f)) {
            Text(
                title,
                color = Colors.text,
                fontWeight = if (strong) FontWeight.SemiBold else FontWeight.Normal,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (subtitle != null) {
                Text(
                    subtitle,
                    color = if (strong) Colors.text else Colors.muted,
                    style = MaterialTheme.typography.bodyMedium,
                    maxLines = subtitleLines,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        trailing()
    }
}

@Composable
fun PersonLine(
    person: Person,
    onClickLabel: String? = null,
    onClick: (() -> Unit)? = null,
    detail: String? = null,
    trailing: @Composable () -> Unit = {},
) = Line(
    person.name,
    subtitle = listOfNotNull("@${person.username}", detail).joinToString(" · "),
    leading = { Avatar(person) },
    modifier = Modifier.semantics {
        contentDescription = listOfNotNull(person.name, person.presence).joinToString()
    },
    onClickLabel = onClickLabel,
    onClick = onClick,
    trailing = trailing,
)

@Composable
fun Section(title: String, count: Int? = null) = Text(
    if (count == null) title else "$title ($count)",
    Modifier.padding(16.dp, 20.dp, 16.dp, 4.dp).semantics { heading() },
    color = Colors.muted,
    style = MaterialTheme.typography.titleSmall,
)

@Composable
fun CountBadge(count: UInt) {
    if (count == 0u) return
    Box(
        Modifier.sizeIn(minWidth = 22.dp, minHeight = 22.dp)
            .background(Colors.accent, RoundedCornerShape(6.dp))
            .padding(horizontal = 6.dp)
            .clearAndSetSemantics {
                contentDescription = if (count == 1u) "1 não lida" else "$count não lidas"
            },
        contentAlignment = Alignment.Center,
    ) {
        Text(
            if (count > 99u) "99+" else "$count",
            color = Colors.onAccent,
            fontSize = 12.sp,
            lineHeight = 16.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

/** Uma tela ou lista sem nada, dizendo o que fazer. */
@Composable
fun Empty(title: String, text: String, action: @Composable () -> Unit = {}) = Column(
    Modifier.fillMaxWidth().padding(32.dp),
    Arrangement.spacedBy(12.dp),
    Alignment.CenterHorizontally,
) {
    Text(title, style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
    Text(text, color = Colors.muted, textAlign = TextAlign.Center)
    action()
}

@Composable
fun Centered(content: @Composable () -> Unit) =
    Box(Modifier.fillMaxSize(), Alignment.Center) { content() }

/** Só aparece sem conexão: com ela, não há o que dizer. */
@Composable
fun ConnectionBar(connection: Connection, onRetry: () -> Unit) {
    val text = when (connection) {
        Connection.Online -> return
        Connection.Connecting -> "Conectando…"
        is Connection.Waiting -> "Sem conexão. Tentando…"
    }
    Surface(color = Colors.raised) {
        Row(
            Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(start = 16.dp, end = 4.dp)
                .semantics { liveRegion = LiveRegionMode.Polite },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(text, Modifier.weight(1f), color = Colors.warning)
            if (connection is Connection.Waiting) TextButton(onRetry) { Text("Tentar já") }
        }
    }
}

/** O botão de três pontos com as ações de uma linha ou tela. */
@Composable
fun MoreMenu(label: String, vararg items: Pair<String, () -> Unit>) {
    var open by remember { mutableStateOf(false) }
    Box {
        GlyphButton(R.drawable.ic_more, label, tint = Colors.muted) { open = true }
        DropdownMenu(open, { open = false }) {
            for ((text, action) in items) {
                DropdownMenuItem({ Text(text) }, {
                    open = false
                    action()
                })
            }
        }
    }
}

/** Copia para a área de transferência. O Android 13 ou mais novo já mostra que copiou. */
fun Context.copy(text: String) {
    getSystemService(ClipboardManager::class.java)
        .setPrimaryClip(ClipData.newPlainText("Mensagem", text))
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
        Toast.makeText(this, "Copiado", Toast.LENGTH_SHORT).show()
    }
}

/** Confirma o que não dá para desfazer com um toque. */
@Composable
fun Confirm(
    title: String,
    text: String,
    action: String,
    onDismiss: () -> Unit,
    onConfirm: () -> Unit,
) = AlertDialog(
    onDismissRequest = onDismiss,
    title = { Text(title) },
    text = { Text(text) },
    confirmButton = {
        FillButton(action, danger = true) {
            onDismiss()
            onConfirm()
        }
    },
    dismissButton = { TextButton(onDismiss) { Text("Cancelar") } },
)
