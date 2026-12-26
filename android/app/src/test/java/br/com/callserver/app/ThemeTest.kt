package br.com.callserver.app

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ThemeTest {
    /** O contraste entre duas cores opacas, pela fórmula do WCAG 2. */
    private fun contrast(a: Color, b: Color): Float {
        val (dark, light) = listOf(a.luminance(), b.luminance()).sorted()
        return (light + 0.05f) / (dark + 0.05f)
    }

    /** Cada cor de `fronts`, sobre cada um dos fundos, tem pelo menos `min`. */
    private fun check(min: Float, fronts: Map<String, Color>, backs: Map<String, Color>) {
        for ((front, a) in fronts) for ((back, b) in backs) {
            val ratio = contrast(a, b)
            assertTrue("$front sobre $back: %.2f".format(ratio), ratio >= min)
        }
    }

    @Test
    fun `os dois temas se leem em todos os fundos`() {
        for ((name, c) in listOf("escuro" to DARK, "claro" to LIGHT)) {
            val backs = mapOf(
                "$name fundo" to c.background, "$name painel" to c.panel, "$name botão" to c.raised,
            )
            check(
                TEXT,
                mapOf(
                    "texto" to c.text, "atenuado" to c.muted, "destaque" to c.accentText,
                    "vermelho" to c.danger, "aviso" to c.warning,
                ),
                backs,
            )
            check(SHAPE, mapOf("fala" to c.speaking, "borda do campo" to c.fieldBorder), backs - "$name botão")
            check(TEXT, mapOf("texto da ação" to c.onAccent), mapOf("$name destaque" to c.accent))
            check(TEXT, mapOf("texto do perigo" to c.onDanger), mapOf("$name perigo" to c.dangerFill))
        }
    }

    @Test
    fun `cada pessoa tem a cor que tem no computador`() {
        val id = { last: String -> "0198f3c2-7b1e-7a44-9c0d-3e5f6a7b8c$last" }
        // O último byte do id, dividido por oito cores: o resto é a posição, como no desktop.
        assertEquals(Color(0xFFA45859), DARK.person(id("00")))
        assertEquals(Color(0xFF7A7424), DARK.person(id("0a")))
        assertEquals(Color(0xFF925B8D), LIGHT.person(id("ff")))
        for (last in 0..7) {
            assertTrue(contrast(Color.White, DARK.person(id("0$last"))) >= TEXT)
        }
    }

    private companion object {
        const val TEXT = 4.5f
        const val SHAPE = 3f
    }
}
