package br.com.callserver.app

import android.app.Application
import android.net.ConnectivityManager
import android.net.Network
import android.os.Build
import android.provider.Settings
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ProcessLifecycleOwner
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.launch
import uniffi.call_mobile.CallApp

class CallApplication : Application() {
    lateinit var store: Store
        private set
    lateinit var line: PhoneLine
        private set
    val camera by lazy { SelfCamera(this, store) }
    val notices by lazy { CallNotices(this) }

    override fun onCreate() {
        super.onCreate()
        // `noBackupFilesDir`: outra tranca, além do manifesto, para nada disto sair do aparelho.
        val updater = BuildConfig.UPDATE_URL?.let { url ->
            Updater(
                url, BuildConfig.VERSION_CODE.toLong(), cacheDir, PackageUpdate(this),
                idle = { store.call.first { it == null } },
            )
        }
        store = Store(Vault(noBackupFilesDir.resolve("sessao")), updater) { session, watcher ->
            CallApp(BuildConfig.CALL_URL, noBackupFilesDir.path, deviceName(), session, watcher)
        }
        line = PhoneLine(this, store.app)
        watchCall()
        // Fora de chamada, a conexão só existe com o app na tela: o Android a congelaria.
        ProcessLifecycleOwner.get().lifecycle.addObserver(object : DefaultLifecycleObserver {
            override fun onStart(owner: LifecycleOwner) {
                // A permissão pode ter mudado nas configurações do Android.
                store.app.microphone(hasMicrophone())
                store.app.front()
                updater?.front()
            }

            override fun onStop(owner: LifecycleOwner) = store.app.back()
        })
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) = store.app.networkUp()
                override fun onLost(network: Network) = store.app.networkDown()
            },
        )
    }

    /** O nome que a pessoa deu ao celular ou, sem ele, o modelo. */
    private fun deviceName() =
        Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL

    /** O serviço e o toque acompanham a chamada, com ou sem uma tela aberta. */
    private fun watchCall() {
        val scope = MainScope()
        store.call.map { it != null }.distinctUntilChanged()
            .onEach { if (it) CallService.start(this) }.launchIn(scope)
        store.ringing.onEach(notices::ring).launchIn(scope)
        scope.launch {
            store.call.map { call -> call?.people?.any { it.me && it.camera } == true }
                .distinctUntilChanged().collectLatest { if (it) camera.run() }
        }
    }
}
