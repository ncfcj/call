package br.com.callserver.app

import android.app.Application
import android.net.ConnectivityManager
import android.net.Network
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ProcessLifecycleOwner
import uniffi.call_mobile.CallApp

class CallApplication : Application() {
    lateinit var store: Store
        private set

    override fun onCreate() {
        super.onCreate()
        // `noBackupFilesDir`: outra tranca, além do manifesto, para nada disto sair do aparelho.
        val updater = BuildConfig.UPDATE_URL?.let { url ->
            Updater(url, BuildConfig.VERSION_CODE.toLong(), cacheDir, PackageUpdate(this))
        }
        store = Store(Vault(noBackupFilesDir.resolve("sessao")), updater) { session, watcher ->
            CallApp(BuildConfig.CALL_URL, noBackupFilesDir.path, session, watcher)
        }
        // A conexão só existe com o app na tela: o Android a congelaria de qualquer jeito.
        ProcessLifecycleOwner.get().lifecycle.addObserver(object : DefaultLifecycleObserver {
            override fun onStart(owner: LifecycleOwner) {
                store.app.front()
                updater?.front()
            }

            override fun onStop(owner: LifecycleOwner) = store.app.back()
        })
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(
            object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) = store.app.networkChanged()
                override fun onLost(network: Network) = store.app.networkChanged()
            },
        )
    }
}
