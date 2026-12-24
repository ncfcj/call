package br.com.callserver.app

import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONException
import org.json.JSONObject

/** Uma versão publicada, como o `android.json` da release a descreve. */
data class Release(
    val code: Long,
    val name: String,
    val url: String,
    val sha256: String,
    val notes: String,
) {
    companion object {
        fun parse(json: String) = JSONObject(json).run {
            Release(
                getLong("code"),
                getString("name"),
                getString("url"),
                getString("sha256"),
                getString("notes"),
            )
        }
    }
}

sealed interface Update {
    /** Ainda não procurou, ou não conseguiu e ninguém pediu. */
    data object Unknown : Update
    data object Checking : Update
    data object Latest : Update

    /** A procura que a pessoa pediu não deu certo. */
    data object CheckFailed : Update

    /** Há uma versão nova. `problem` diz por que a última tentativa de instalar não deu certo. */
    data class Available(val release: Release, val problem: String? = null) : Update

    /** Falta deixar o Call instalar apps, nas configurações do Android. */
    data class NeedsPermission(val release: Release) : Update
    data class Downloading(val release: Release, val percent: Int) : Update
    data class Installing(val release: Release) : Update
}

/** Como terminou uma instalação que não fechou o app. */
sealed interface Outcome {
    /** A pessoa desistiu na pergunta do Android. */
    data object Cancelled : Outcome
    data class Failed(val reason: String) : Outcome
}

/** A parte que só o Android faz. */
interface Installer {
    /** O Android já deixa o Call instalar apps? */
    fun allowed(): Boolean

    /** Abre a tela do Android em que a pessoa deixa. */
    fun askPermission()

    /** Entrega o APK ao Android. Dando certo, ele fecha o app; senão, chama `done`. */
    fun install(apk: File, done: (Outcome) -> Unit)
}

/**
 * Procura versão nova ao abrir o app e a cada 6 h, e a instala quando a pessoa pede. Quem garante
 * que o APK é nosso é o Android: ele recusa o que não vier assinado com a chave do app instalado.
 */
class Updater(
    private val url: String,
    private val installed: Long,
    private val dir: File,
    private val installer: Installer,
    private val scope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Main),
    private val now: () -> Long = System::currentTimeMillis,
    /** Espera a hora de instalar: isso fecha o app, e nunca no meio de uma chamada. */
    private val idle: suspend () -> Unit = {},
) {
    private val mutable = MutableStateFlow<Update>(Update.Unknown)
    val state: StateFlow<Update> = mutable
    private var checkedAt: Long? = null
    private var job: Job? = null

    /** O app apareceu na tela. */
    fun front() {
        val update = mutable.value
        if (update is Update.NeedsPermission) {
            // Voltou das configurações do Android.
            if (installer.allowed()) install(update.release)
            return
        }
        val last = checkedAt
        if (last == null || now() - last >= INTERVAL_MS) check(asked = false)
    }

    /** Procura agora. `asked`: a pessoa pediu, e quer saber também se não deu certo. */
    fun check(asked: Boolean = true) {
        if (job?.isActive == true) return
        val before = mutable.value
        if (asked) mutable.value = Update.Checking
        job = scope.launch {
            val release = attempt { Release.parse(open(url).use { it.readBytes().decodeToString() }) }
            if (release != null) checkedAt = now()
            mutable.value = when {
                release == null -> if (asked) Update.CheckFailed else before
                release.code > installed -> Update.Available(release)
                else -> Update.Latest
            }
        }
    }

    /** Baixa e instala. Sem a permissão do Android, pede antes. */
    fun install(release: Release) {
        if (job?.isActive == true) return
        if (!installer.allowed()) {
            mutable.value = Update.NeedsPermission(release)
            return
        }
        mutable.value = Update.Downloading(release, 0)
        job = scope.launch {
            val apk = attempt { download(release) }
            if (apk == null) {
                mutable.value = Update.Available(release, "Não deu para baixar. Confira a internet.")
                return@launch
            }
            idle()
            mutable.value = Update.Installing(release)
            installer.install(apk) { outcome ->
                val problem = (outcome as? Outcome.Failed)?.reason
                scope.launch { mutable.value = Update.Available(release, problem) }
            }
        }
    }

    fun askPermission() = installer.askPermission()

    /** Desiste por agora; a versão continua lá. */
    fun dismiss() {
        val update = mutable.value
        if (update is Update.NeedsPermission) mutable.value = Update.Available(update.release)
    }

    private fun download(release: Release): File {
        val apk = dir.resolve("atualizacao.apk")
        val connection = connect(release.url)
        val total = connection.contentLengthLong
        val digest = MessageDigest.getInstance("SHA-256")
        var done = 0L
        connection.inputStream.use { input ->
            apk.outputStream().use { output ->
                val buffer = ByteArray(64 * 1024)
                while (true) {
                    val count = input.read(buffer)
                    if (count < 0) break
                    output.write(buffer, 0, count)
                    digest.update(buffer, 0, count)
                    done += count
                    if (total > 0) {
                        val percent = (done * 100 / total).toInt()
                        mutable.value = Update.Downloading(release, percent)
                    }
                }
            }
        }
        val sha256 = digest.digest().joinToString("") { "%02x".format(it) }
        if (sha256 != release.sha256) {
            apk.delete()
            throw IOException("o APK baixado não é o da release")
        }
        return apk
    }

    private fun open(url: String) = connect(url).inputStream

    private fun connect(url: String) = (URL(url).openConnection() as HttpURLConnection).apply {
        connectTimeout = TIMEOUT_MS
        readTimeout = TIMEOUT_MS
        useCaches = false
    }

    /** Fora da thread da tela. `null` se a rede ou o arquivo não prestou. */
    private suspend fun <T> attempt(block: () -> T): T? = withContext(Dispatchers.IO) {
        try {
            block()
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: IOException) {
            null
        } catch (_: JSONException) {
            null
        }
    }

    private companion object {
        const val INTERVAL_MS = 6 * 60 * 60 * 1_000L
        const val TIMEOUT_MS = 20_000
    }
}
