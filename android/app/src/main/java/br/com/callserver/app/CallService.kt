package br.com.callserver.app

import android.Manifest
import android.annotation.SuppressLint
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.os.IBinder
import android.os.PowerManager
import android.util.Log
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.launch

/**
 * Mantém a chamada viva com a tela apagada, com o app fora da tela e mesmo com ele arrastado para
 * fora dos recentes. Começa e acaba com a chamada.
 */
class CallService : Service() {
    private val scope = MainScope()
    private val store by lazy { (application as CallApplication).store }
    private val line by lazy { (application as CallApplication).line }
    private val notices by lazy { (application as CallApplication).notices }
    private val manager by lazy { getSystemService(NotificationManager::class.java) }
    private var watching: Job? = null
    private var last = 0

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        last = startId
        // O Android exige o aviso a cada pedido, mesmo que a chamada já tenha acabado.
        ServiceCompat.startForeground(
            this, CallNotices.ONGOING_ID, notices.ongoing(store.call.value), types(),
        )
        if (watching?.isActive != true) {
            watching = scope.launch {
                keep()
                ServiceCompat.stopForeground(this@CallService, ServiceCompat.STOP_FOREGROUND_REMOVE)
                // Se outra chamada pediu o serviço enquanto isso, ele continua.
                stopSelf(last)
            }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() = scope.cancel()

    /** Até não haver mais chamada; trocar de uma para outra não para o serviço. */
    private suspend fun keep() = coroutineScope {
        val awake = lock(PowerManager.PARTIAL_WAKE_LOCK, "processador")
        val face = proximity()
        val jobs = listOf(notify(), watchFace(face))
        @SuppressLint("WakelockTimeout") // Vale enquanto a chamada durar.
        awake.acquire()
        try {
            while (true) line.hold(store.call.value ?: break, store.call)
        } finally {
            awake.release()
            jobs.forEach(Job::cancel)
            if (face?.isHeld == true) face.release()
        }
    }

    /** O aviso acompanha a chamada, mas não quem está falando: isso muda a toda hora. */
    private fun CoroutineScope.notify() = store.call
        .map { it?.copy(people = emptyList()) }
        .distinctUntilChanged()
        .onEach { call ->
            if (call != null) manager.notify(CallNotices.ONGOING_ID, notices.ongoing(call))
        }
        .launchIn(this)

    /** Na chamada privada pelo ouvido, a tela apaga perto do rosto. */
    @SuppressLint("WakelockTimeout")
    private fun CoroutineScope.watchFace(lock: PowerManager.WakeLock?) =
        combine(store.call, line.outputs) { call, outputs ->
            // Quem mostra a câmera olha para o celular, mesmo com ele perto.
            call?.person != null && call.people.none { it.me && it.camera } &&
                outputs.current?.kind == Outlet.Kind.Ear
        }.distinctUntilChanged().onEach { near ->
            when {
                lock == null -> {}
                near -> lock.acquire()
                // Espera afastar do rosto para acender.
                lock.isHeld -> lock.release(PowerManager.RELEASE_FLAG_WAIT_FOR_NO_PROXIMITY)
            }
        }.launchIn(this)

    private fun proximity(): PowerManager.WakeLock? {
        val level = PowerManager.PROXIMITY_SCREEN_OFF_WAKE_LOCK
        val supported = getSystemService(PowerManager::class.java).isWakeLockLevelSupported(level)
        return if (supported) lock(level, "rosto") else null
    }

    private fun lock(level: Int, name: String) = getSystemService(PowerManager::class.java)
        .newWakeLock(level, "call:$name").apply { setReferenceCounted(false) }

    /** O microfone só entra com a permissão dada; sem ela, o Android recusaria o serviço. */
    private fun types() = ServiceInfo.FOREGROUND_SERVICE_TYPE_PHONE_CALL or
        if (hasMicrophone()) FOREGROUND_SERVICE_TYPE_MICROPHONE else 0

    companion object {
        /** Só existe do Android 11 em diante; o 10 ignora o que não conhece. */
        @SuppressLint("InlinedApi")
        private const val FOREGROUND_SERVICE_TYPE_MICROPHONE =
            ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE

        fun start(context: Context) {
            try {
                ContextCompat.startForegroundService(
                    context, Intent(context, CallService::class.java),
                )
            } catch (refused: IllegalStateException) {
                // O app saiu da tela antes de a chamada começar.
                Log.w("call", "o Android não deixou o serviço começar", refused)
            }
        }
    }
}

fun Context.hasMicrophone() =
    checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
