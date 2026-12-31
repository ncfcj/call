package br.com.callserver.app

import android.content.pm.PackageInstaller
import java.io.File
import java.net.ServerSocket
import java.security.MessageDigest
import kotlin.concurrent.thread
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** O Android de mentira: anota o que recebeu para instalar. */
class FakeInstaller(var allowed: Boolean = true) : Installer {
    val installed = mutableListOf<String>()
    var asked = 0
    var done: (Outcome) -> Unit = {}

    override fun allowed() = allowed
    override fun askPermission() {
        asked++
    }

    override fun install(apk: File, done: (Outcome) -> Unit) {
        this.done = done
        installed += apk.readText()
    }
}

/** Um GitHub de mentira, com o `android.json` e o APK. */
class FakeReleases : AutoCloseable {
    private val socket = ServerSocket(0)
    val files = mutableMapOf<String, String>()
    @Volatile var requests = 0

    init {
        thread(isDaemon = true) {
            while (!socket.isClosed) {
                runCatching {
                    socket.accept().use { client ->
                        val reader = client.getInputStream().bufferedReader()
                        val path = reader.readLine().split(" ")[1]
                        while (!reader.readLine().isNullOrEmpty()) Unit
                        requests++
                        val body = files[path]
                        val status = if (body == null) "404 Not Found" else "200 OK"
                        val bytes = body.orEmpty().toByteArray()
                        client.getOutputStream().write(
                            "HTTP/1.1 $status\r\nContent-Length: ${bytes.size}\r\nConnection: close\r\n\r\n"
                                .toByteArray() + bytes,
                        )
                    }
                }
            }
        }
    }

    fun url(path: String) = "http://127.0.0.1:${socket.localPort}$path"

    fun publish(code: Long, apk: String = "apk $code", sha256: String = sha256(apk)) {
        files["/call.apk"] = apk
        files["/android.json"] = JSONObject()
            .put("code", code).put("name", "0.$code.0").put("url", url("/call.apk"))
            .put("sha256", sha256).put("notes", "- um\n- dois").toString()
    }

    override fun close() = socket.close()

    private fun sha256(text: String) = MessageDigest.getInstance("SHA-256")
        .digest(text.toByteArray()).joinToString("") { "%02x".format(it) }
}

@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class)
class UpdaterTest {
    @get:Rule
    val folder = TemporaryFolder()
    private val releases = FakeReleases()
    private val installer = FakeInstaller()
    private var clock = 1_000L
    private val updater by lazy {
        Updater(
            releases.url("/android.json"), 5, folder.root, installer,
            CoroutineScope(Dispatchers.Unconfined), { clock },
        )
    }

    @After
    fun close() = releases.close()

    private inline fun <reified T : Update> until() = runBlocking {
        withTimeout(10_000) { updater.state.first { it is T } as T }
    }

    /** A tarefa anterior ainda pode estar terminando, e aí o `Updater` ignora o pedido. */
    private fun install() {
        val found = until<Update.Available>()
        while (updater.state.value === found) {
            updater.install(found.release)
            Thread.sleep(5)
        }
    }

    @Test
    fun `ao abrir procura, e de novo so depois de seis horas`() {
        releases.publish(5)
        updater.front()
        until<Update.Latest>()
        clock += 6 * 60 * 60 * 1_000L - 1
        updater.front()
        assertEquals(1, releases.requests)
        releases.publish(6)
        clock += 1
        // A primeira procura ainda pode estar terminando.
        while (updater.state.value is Update.Latest) {
            updater.front()
            Thread.sleep(5)
        }
        assertEquals("0.6.0", until<Update.Available>().release.name)
        assertEquals("- um\n- dois", until<Update.Available>().release.notes)
    }

    @Test
    fun `uma versao mais velha que a instalada nao e novidade`() {
        releases.publish(4)
        updater.check()
        until<Update.Latest>()
    }

    @Test
    fun `sem rede so avisa quem pediu e tenta de novo na proxima vez`() {
        updater.front()
        while (releases.requests == 0) Thread.sleep(5)
        releases.publish(6)
        // A primeira ainda pode estar terminando.
        while (updater.state.value is Update.Unknown) {
            updater.front()
            Thread.sleep(5)
        }
        until<Update.Available>()

        releases.files["/android.json"] = "não é json"
        while (updater.state.value is Update.Available) {
            updater.check()
            Thread.sleep(5)
        }
        until<Update.CheckFailed>()
    }

    @Test
    fun `atualizar baixa o APK e o entrega ao Android`() {
        releases.publish(6, apk = "a versão nova")
        updater.check()
        install()
        until<Update.Installing>()
        while (installer.installed.isEmpty()) Thread.sleep(5)
        assertEquals(listOf("a versão nova"), installer.installed)

        installer.done(Outcome.Cancelled)
        assertNull(until<Update.Available>().problem)
        install()
        until<Update.Installing>()
        while (installer.installed.size < 2) Thread.sleep(5)
        installer.done(Outcome.Failed("sem espaço"))
        assertEquals("sem espaço", until<Update.Available>().problem)
    }

    @Test
    fun `um APK diferente do publicado nao chega ao Android`() {
        releases.publish(6, sha256 = "00")
        updater.check()
        install()
        runBlocking {
            withTimeout(10_000) {
                updater.state.first { (it as? Update.Available)?.problem != null }
            }
        }
        assertTrue(installer.installed.isEmpty())
        assertFalse(folder.root.resolve("atualizacao.apk").exists())
    }

    @Test
    fun `sem a permissao pede antes e continua ao voltar das configuracoes`() {
        installer.allowed = false
        releases.publish(6)
        updater.check()
        install()
        until<Update.NeedsPermission>()
        updater.askPermission()
        assertEquals(1, installer.asked)
        updater.front()
        until<Update.NeedsPermission>()
        updater.dismiss()
        install()

        installer.allowed = true
        updater.front()
        until<Update.Installing>()
        // A pasta some com o fim do teste, e o APK ainda pode estar sendo lido.
        while (installer.installed.isEmpty()) Thread.sleep(5)
    }

    @Test
    fun `cada resposta do Android tem o seu texto`() {
        assertNull(PackageUpdate.outcome(PackageInstaller.STATUS_SUCCESS))
        assertEquals(
            Outcome.Cancelled,
            PackageUpdate.outcome(PackageInstaller.STATUS_FAILURE_ABORTED),
        )
        val blocked = PackageUpdate.outcome(PackageInstaller.STATUS_FAILURE_BLOCKED)
        assertTrue((blocked as Outcome.Failed).reason.contains("Bloqueador automático"))
    }
}
