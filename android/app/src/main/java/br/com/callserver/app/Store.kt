package br.com.callserver.app

import android.graphics.Rect
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.call_mobile.AppException
import uniffi.call_mobile.Call
import uniffi.call_mobile.CallAppInterface
import uniffi.call_mobile.Person
import uniffi.call_mobile.PictureKind
import uniffi.call_mobile.Watcher

/**
 * A ligação entre o miolo e as telas: relê os retratos quando ele avisa que mudaram, e leva as
 * ações até ele. Um por processo, como o miolo. As regras ficam todas lá.
 */
class Store(
    private val vault: Vault,
    /** `null` num APK de teste, que não se atualiza. */
    val updater: Updater? = null,
    /** Onde os retratos são lidos. */
    private val reading: CoroutineDispatcher = Dispatchers.Default,
    open: (session: String?, Watcher) -> CallAppInterface,
) : Watcher {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val changes = MutableStateFlow(0L)
    private val messages = Channel<String>(Channel.UNLIMITED)

    /** Os avisos curtos do pé da tela. */
    val notices = messages.receiveAsFlow()

    private val current = MutableStateFlow<Call?>(null)
    private val caller = MutableStateFlow<Person?>(null)

    /** A chamada em que você está. */
    val call: StateFlow<Call?> = current

    /** Quem liga para você agora. */
    val ringing: StateFlow<Person?> = caller

    /** O que a pessoa tocou no aviso da chamada, para a tela fazer. */
    val asked = MutableStateFlow<CallAsk?>(null)

    /** A tela ou a câmera que a pessoa escolheu ver em destaque. */
    val watching = MutableStateFlow<Shown?>(null)

    /** O destaque está mesmo na tela: ao sair do app, ele segue numa janela flutuante. */
    val looking = MutableStateFlow(false)

    /** Onde o destaque está na janela do app: é dali que a janela flutuante sai. */
    val place = MutableStateFlow<Rect?>(null)

    /** O app está encolhido na janela flutuante. */
    val floating = MutableStateFlow(false)

    /** Vídeo nos dados móveis, só até o fim desta chamada. */
    val mobileVideo = MutableStateFlow(false)

    /** Quantas imagens escolhidas ainda estão abrindo, por conversa. */
    val opening = MutableStateFlow<Map<String, Int>>(emptyMap())

    /** `null` até o miolo abrir: com uma conta guardada, ele já avisa de mudanças enquanto abre. */
    @Volatile private var opened: CallAppInterface? = null

    val app: CallAppInterface = open(vault.read(), this).also { opened = it }

    val pictures = Pictures(reading) { kind, id ->
        when (kind) {
            Picture.PHOTO -> app.picture(PictureKind.PHOTO, id)
            Picture.BANNER -> app.picture(PictureKind.BANNER, id)
            Picture.THUMB -> app.thumb(id)
        }
    }

    init {
        callChanged()
    }

    override fun changed() = changes.update { it + 1 }

    override fun callChanged() {
        val app = opened ?: return
        // De qualquer thread, e várias vezes por segundo enquanto alguém fala: um retrato por vez,
        // para um velho não ficar no lugar do novo.
        synchronized(current) {
            current.value = app.call()
            caller.value = app.ringing()
            if (current.value == null) {
                watching.value = null
                mobileVideo.value = false
            }
        }
    }

    override fun notice(text: String) {
        messages.trySend(text)
    }

    override fun keepSession(session: String?) {
        // Sem conseguir gravar (sem espaço), a conta segue aberta até o app fechar.
        runCatching { vault.write(session) }
    }

    /** Faz uma ação até o fim, mesmo que a tela feche. Se não deu certo, um aviso diz por quê. */
    fun act(action: suspend CallAppInterface.() -> Unit) {
        scope.launch {
            try {
                app.action()
            } catch (refused: AppException) {
                notice(refused.text())
            }
        }
    }

    /** Um retrato sempre atual. Sai da thread da tela: uma conversa longa custa para montar. */
    @Composable
    fun <T> watch(vararg keys: Any?, read: CallAppInterface.() -> T): State<T> {
        val state = remember(*keys) { mutableStateOf(app.read()) }
        LaunchedEffect(state) {
            changes.collect { state.value = withContext(reading) { app.read() } }
        }
        return state
    }
}

/** O que se pede à tela pelo aviso da chamada. */
enum class CallAsk { Show, Answer }

/** O texto para mostrar; ele já vem pronto do miolo. */
fun AppException.text() = (this as AppException.Refused).text
