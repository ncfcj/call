package br.com.callserver.app

import androidx.activity.ComponentActivity
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.click
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.text.TextLayoutResult
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.call_mobile.ChatLink

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class LinksTest {
    @get:Rule
    val ui = createAndroidComposeRule<ComponentActivity>()
    private val app = FakeApp()
    private val store = Store(testVault(), null, Dispatchers.Unconfined) { _, _ -> app }

    private fun start(text: String, vararg links: ChatLink) {
        app.chatNow = app.chatNow!!.copy(messages = listOf(message(1, text, links = links.toList())))
        ui.setContent { CallUi(store, PhoneLine(ui.activity, app)) }
        ui.onNodeWithText("oi, bora jogar?").performClick()
        ui.waitForIdle()
    }

    /** O link de [written] em [text], que abre [url]. */
    private fun link(text: String, written: String, url: String, realSite: String? = null): ChatLink {
        val start = text.indexOf(written)
        return ChatLink(start.toUInt(), (start + written.length).toUInt(), url, realSite)
    }

    /** O endereço que foi para o navegador desde a última pergunta. */
    private fun opened() = shadowOf(ui.activity).nextStartedActivity?.dataString

    private fun message(text: String) = ui.onNodeWithText(text, useUnmergedTree = true)

    /** O meio da letra [index] da mensagem. */
    private fun letter(text: String, index: Int): Offset {
        val found = mutableListOf<TextLayoutResult>()
        message(text).fetchSemanticsNode().config[SemanticsActions.GetTextLayoutResult].action!!(found)
        return found.single().getBoundingBox(index).center
    }

    private fun tap(text: String, index: Int) {
        val at = letter(text, index)
        message(text).performTouchInput { click(at) }
        ui.waitForIdle()
    }

    private fun actionsOpen() = ui.onAllNodesWithText("Copiar").fetchSemanticsNodes().isNotEmpty()

    @Test
    fun `o toque abre so o link embaixo do dedo`() {
        val text = "veja a.com e b.com"
        start(text, link(text, "a.com", "https://a.com/"), link(text, "b.com", "https://b.com/"))
        for (i in listOf(5, 9)) {
            tap(text, i)
            assertEquals("https://a.com/", opened())
        }
        tap(text, 13)
        assertEquals("https://b.com/", opened())
        assertTrue(!actionsOpen())
        tap(text, 1)
        assertNull(opened())
        assertTrue(actionsOpen())
    }

    @Test
    fun `o toque demorado num link mostra as acoes, e da para copiar so ele`() {
        val text = "veja www.a.com"
        start(text, link(text, "www.a.com", "https://www.a.com/"))
        val at = letter(text, 8)
        message(text).performTouchInput { longClick(at) }
        ui.waitForIdle()
        assertNull(opened())
        ui.onNodeWithText("Copiar link").performClick()
        val clips = ui.activity.getSystemService(android.content.ClipboardManager::class.java)
        assertEquals("https://www.a.com/", clips.primaryClip!!.getItemAt(0).text)
    }

    @Test
    fun `depois do fim da linha nao ha link`() {
        val text = "a.com\numa linha bem mais comprida"
        start(text, link(text, "a.com", "https://a.com/"))
        val last = letter(text, 20)
        val first = letter(text, 1)
        message(text).performTouchInput { click(Offset(last.x, first.y)) }
        ui.waitForIdle()
        assertNull(opened())
        assertTrue(actionsOpen())
    }

    @Test
    fun `um link que engana pergunta antes, com o site de verdade`() {
        val text = "https://аpple.com"
        start(text, link(text, text, "https://xn--pple-43d.com/", "xn--pple-43d.com"))
        tap(text, 10)
        assertNull(opened())
        ui.onNodeWithText("xn--pple-43d.com", substring = true).assertIsDisplayed()
        ui.onNodeWithText("Cancelar").performClick()
        ui.waitForIdle()
        assertNull(opened())
        tap(text, 10)
        ui.onNodeWithText("Abrir").performClick()
        ui.waitForIdle()
        assertEquals("https://xn--pple-43d.com/", opened())
    }

    @Test
    fun `o leitor de tela abre o link por uma acao da mensagem`() {
        val text = "veja a.com"
        start(text, link(text, "a.com", "https://a.com/"))
        val row = ui.onNode(hasContentDescription(text, substring = true)).fetchSemanticsNode()
        val action = row.config[SemanticsActions.CustomActions].single()
        assertEquals("Abrir https://a.com/", action.label)
        ui.runOnUiThread { action.action() }
        assertEquals("https://a.com/", opened())
    }
}
