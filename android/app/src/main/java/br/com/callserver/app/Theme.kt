package br.com.callserver.app

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/** As cores do desktop (`desktop/src/theme.rs`), num lugar só para a refatoração visual trocar. */
object Colors {
    val background = Color(0xFF313338)
    val bar = Color(0xFF2B2D31)
    val float = Color(0xFF1E1F22)
    val high = Color(0xFF383A40)
    val divider = Color(0xFF3F4147)
    val text = Color(0xFFDBDEE1)
    val muted = Color(0xFFA3A9B2)
    val online = Color(0xFF23A55A)
    val call = Color(0xFF57D68D)
    /** O verde de fundo do botão de atender: o branco se lê sobre ele. */
    val answer = Color(0xFF1A7F45)
    val danger = Color(0xFFF23F43)
    val dangerFill = Color(0xFFD22D39)
    val primary = Color(0xFF5865F2)
    val warning = Color(0xFFF0B232)
    val onFill = Color.White

    /** O roxo que se lê como texto; o de cima é só para fundo de botão. */
    val primaryText = Color(0xFFB0B8FF)

    /** Vermelho que se lê como texto sobre os fundos daqui. */
    val dangerText = Color(0xFFFF8A8C)
}

@Composable
fun CallTheme(content: @Composable () -> Unit) = MaterialTheme(
    colorScheme = darkColorScheme(
        primary = Colors.primaryText,
        onPrimary = Colors.float,
        secondaryContainer = Colors.primary,
        onSecondaryContainer = Colors.onFill,
        background = Colors.background,
        onBackground = Colors.text,
        surface = Colors.background,
        onSurface = Colors.text,
        onSurfaceVariant = Colors.muted,
        surfaceContainerLowest = Colors.float,
        surfaceContainerLow = Colors.bar,
        surfaceContainer = Colors.bar,
        surfaceContainerHigh = Colors.bar,
        surfaceContainerHighest = Colors.high,
        inverseSurface = Colors.float,
        inverseOnSurface = Colors.text,
        outline = Colors.muted,
        outlineVariant = Colors.divider,
        error = Colors.dangerText,
        onError = Colors.float,
    ),
    content = content,
)
