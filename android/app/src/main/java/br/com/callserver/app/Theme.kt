package br.com.callserver.app

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** As cores de um tema, pelo papel. Os papéis e os valores são os do desktop (`theme.rs`). */
class Palette(
    val background: Color,
    /** As barras, os menus e os diálogos. */
    val panel: Color,
    /** Botões neutros, campos e o que está escolhido. */
    val raised: Color,
    val divider: Color,
    /** A borda que mostra onde é o campo. */
    val fieldBorder: Color,
    val text: Color,
    val muted: Color,
    /** A ação principal da tela, com `onAccent` por cima. */
    val accent: Color,
    val onAccent: Color,
    /** O destaque em texto e em ícone. */
    val accentText: Color,
    /** Quem está falando, e quem está online. */
    val speaking: Color,
    /** O vermelho de texto, ícone e contorno. */
    val danger: Color,
    /** O fundo vermelho, com `onDanger` por cima. */
    val dangerFill: Color,
    val onDanger: Color,
    val warning: Color,
) {
    /** A cor do avatar de alguém, a mesma do desktop: sai do último byte do id. */
    fun person(id: String): Color =
        PEOPLE[(id.takeLast(2).toIntOrNull(16) ?: 0) % PEOPLE.size]
}

/** O fundo dos avatares, com texto branco. */
private val PEOPLE = listOf(
    Color(0xFFA45859), Color(0xFF9C622F), Color(0xFF7A7424), Color(0xFF3F7F4F),
    Color(0xFF017F7F), Color(0xFF2F77A4), Color(0xFF6C68A9), Color(0xFF925B8D),
)

/** Grafite e brasa. */
val DARK = Palette(
    background = Color(0xFF171513),
    panel = Color(0xFF1F1C19),
    raised = Color(0xFF2A2622),
    divider = Color(0xFF46413E),
    fieldBorder = Color(0xFF787069),
    text = Color(0xFFEDE6DC),
    muted = Color(0xFFA89F94),
    accent = Color(0xFFE8743B),
    onAccent = Color(0xFF1A0F08),
    accentText = Color(0xFFED7940),
    speaking = Color(0xFF6FE79F),
    danger = Color(0xFFFF688D),
    dangerFill = Color(0xFFC53760),
    onDanger = Color(0xFFFDF9F9),
    warning = Color(0xFFE7BF57),
)

/** Névoa e brasa. */
val LIGHT = Palette(
    background = Color(0xFFF1F4F5),
    panel = Color(0xFFE7EAEB),
    raised = Color(0xFFDCDEDF),
    divider = Color(0xFFBBBEBF),
    fieldBorder = Color(0xFF797D7D),
    text = Color(0xFF191B1C),
    muted = Color(0xFF555959),
    accent = Color(0xFFBA4F1F),
    onAccent = Color(0xFFFDF9F8),
    accentText = Color(0xFF9B3700),
    speaking = Color(0xFF05844B),
    danger = Color(0xFF9C113F),
    dangerFill = Color(0xFFC6375C),
    onDanger = Color(0xFFFDF9F9),
    warning = Color(0xFF6F5503),
)

private val LocalPalette = staticCompositionLocalOf { DARK }

/** As cores do tema de agora. */
val Colors: Palette
    @Composable @ReadOnlyComposable get() = LocalPalette.current

/** Os cantos dos controles e os dos avatares e botões grandes. */
val CORNER = RoundedCornerShape(8.dp)
val BIG_CORNER = RoundedCornerShape(12.dp)

// As fontes e os ícones são os do desktop; as licenças vão no APK, em `assets/licencas`.
private val BODY = FontFamily(
    Font(R.font.atkinson_regular),
    Font(R.font.atkinson_semibold, FontWeight.SemiBold),
)
private val TITLE = FontFamily(Font(R.font.bricolage_bold, FontWeight.Bold))

private val TYPOGRAPHY = Typography().run {
    fun TextStyle.title() = copy(fontFamily = TITLE, fontWeight = FontWeight.Bold)
    // O espaço extra entre letras do Material é para a Roboto; a Atkinson já é larga.
    fun TextStyle.body() = copy(fontFamily = BODY, letterSpacing = 0.sp)
    fun TextStyle.strong() = body().copy(fontWeight = FontWeight.SemiBold)
    Typography(
        displayLarge.title(), displayMedium.title(), displaySmall.title(),
        headlineLarge.title(), headlineMedium.title(), headlineSmall.title(),
        titleLarge.title(), titleMedium.strong(), titleSmall.strong(),
        bodyLarge.body(), bodyMedium.body(), bodySmall.body(),
        labelLarge.strong(), labelMedium.strong(), labelSmall.strong(),
    )
}

private val SHAPES = Shapes(CORNER, CORNER, BIG_CORNER, BIG_CORNER, RoundedCornerShape(16.dp))

/** O visual do app: claro ou escuro, como o celular estiver. */
@Composable
fun CallTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val colors = if (dark) DARK else LIGHT
    val base = if (dark) darkColorScheme() else lightColorScheme()
    MaterialTheme(
        base.copy(
            primary = colors.accentText,
            onPrimary = colors.onAccent,
            // O nome da aba aberta.
            secondary = colors.text,
            secondaryContainer = colors.raised,
            onSecondaryContainer = colors.text,
            background = colors.background,
            onBackground = colors.text,
            surface = colors.background,
            onSurface = colors.text,
            onSurfaceVariant = colors.muted,
            surfaceContainerLowest = colors.background,
            surfaceContainerLow = colors.panel,
            surfaceContainer = colors.panel,
            surfaceContainerHigh = colors.panel,
            surfaceContainerHighest = colors.raised,
            inverseSurface = colors.text,
            inverseOnSurface = colors.background,
            outline = colors.fieldBorder,
            outlineVariant = colors.divider,
            error = colors.danger,
            onError = colors.background,
        ),
        shapes = SHAPES,
        typography = TYPOGRAPHY,
    ) {
        CompositionLocalProvider(
            LocalPalette provides colors,
            LocalContentColor provides colors.text,
            content = content,
        )
    }
}

/** Atrás de um vídeo o fundo é preto nos dois temas: por cima dele, valem as cores do escuro. */
@Composable
fun OnVideo(content: @Composable () -> Unit) = CallTheme(dark = true, content)
