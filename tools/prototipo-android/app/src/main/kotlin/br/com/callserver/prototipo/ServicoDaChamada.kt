package br.com.callserver.prototipo

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.media.audiofx.AcousticEchoCanceler
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.BatteryManager
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.os.SystemClock
import java.io.IOException
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

/** Mantém a chamada com a tela apagada, volta sozinha quando a rede muda e anota os números. */
class ServicoDaChamada : Service() {
    private enum class Pedido { ENTRAR, REDE_MUDOU, SAIR }

    private val pedidos = LinkedBlockingQueue<Pedido>()
    private lateinit var audio: AudioManager
    private lateinit var redes: ConnectivityManager
    private lateinit var acordado: PowerManager.WakeLock
    private var sala = ""
    private var rede: Network? = null
    private var linha: Thread? = null

    private val aviso = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
            val antes = rede
            rede = network
            val tipo = redes.getNetworkCapabilities(network)
            val nome = when {
                tipo == null -> "?"
                tipo.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> "Wi-Fi"
                tipo.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> "dados móveis"
                else -> "outra"
            }
            Relatorio.anotar("rede: $nome")
            if (antes != null && antes != network) pedidos.add(Pedido.REDE_MUDOU)
        }

        override fun onLost(network: Network) = Relatorio.anotar("rede: perdida")
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ENTRAR -> comecar(checkNotNull(intent.getStringExtra(SALA)))
            SAIR -> pedidos.add(Pedido.SAIR)
        }
        return START_NOT_STICKY
    }

    private fun comecar(sala: String) {
        if (linha != null) return
        this.sala = sala
        startForeground(1, notificacao(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        audio = getSystemService(AudioManager::class.java)
        redes = getSystemService(ConnectivityManager::class.java)
        acordado = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "call:chamada")
        acordado.acquire(TimeUnit.HOURS.toMillis(4))
        audio.mode = AudioManager.MODE_IN_COMMUNICATION
        altoFalante(this, true)
        ativa = true
        pedidos.add(Pedido.ENTRAR)
        redes.registerDefaultNetworkCallback(aviso)
        linha = Thread(::rodar, "chamada").apply { start() }
    }

    private fun rodar() {
        var proximaAnotacao = 0L
        var espera = 500L
        // Quando a rede mudou ou a conexão caiu, até a primeira voz de volta.
        var voltandoDesde: Long? = null
        while (true) {
            val pedido = pedidos.poll(if (voltandoDesde == null) 500 else 50, TimeUnit.MILLISECONDS)
            if (pedido == Pedido.SAIR) break
            val agora = SystemClock.elapsedRealtime()
            if (pedido != null) {
                if (pedido == Pedido.REDE_MUDOU) voltandoDesde = agora
                espera = 500L
                entrar()
            }
            val n = Nativo.mapa()
            when (n["estado"]) {
                "removido" -> {
                    Relatorio.anotar("removido: ${n["motivo"]}")
                    motivo = "Você entrou por outro aparelho, ou foi tirado da sala."
                    break
                }
                "caiu" -> {
                    if (voltandoDesde == null) voltandoDesde = agora
                    Relatorio.anotar("caiu: ${n["motivo"]}")
                    // Dorme sem perder um aviso de rede nova, que acorda na hora.
                    val outro = pedidos.poll(espera, TimeUnit.MILLISECONDS)
                    espera = minOf(espera * 2, 8_000)
                    if (outro == Pedido.SAIR) break
                    entrar()
                }
                "na sala" -> {
                    espera = 500L
                    val voz = n["ultima_voz_ms"]?.toLongOrNull() ?: -1
                    val desde = voltandoDesde
                    if (desde != null && voz >= 0) {
                        Relatorio.anotar("voltou: voz ${agora - voz - desde} ms depois da queda")
                        voltandoDesde = null
                    } else if (desde != null && agora - desde > 30_000) {
                        Relatorio.anotar("voltou à sala, mas ninguém falou em 30 s")
                        voltandoDesde = null
                    }
                }
            }
            if (agora >= proximaAnotacao) {
                proximaAnotacao = agora + 10_000
                Relatorio.anotar(resumo(n))
            }
        }
        encerrar()
    }

    private fun entrar() {
        val inicio = SystemClock.elapsedRealtime()
        val erro = try {
            val (url, token) = Api.tokenDaSala(sala)
            Nativo.entrar(url, token, eco)
        } catch (e: IOException) {
            // Sem rede nem para pedir o token: tenta de novo daqui a pouco.
            Thread.sleep(1_000)
            pedidos.add(Pedido.ENTRAR)
            e.message ?: "sem rede"
        }
        val levou = SystemClock.elapsedRealtime() - inicio
        Relatorio.anotar(if (erro.isEmpty()) "entrou em $levou ms" else "não entrou: $erro")
    }

    private fun resumo(n: Map<String, String>): String {
        val bateria = getSystemService(BatteryManager::class.java)
        val energia = getSystemService(PowerManager::class.java)
        val aec = n["sessao_do_audio"]?.toIntOrNull()?.takeIf { it > 0 }?.let(::eco) ?: "sem sessão"
        return "bateria=${bateria.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)}% " +
            "corrente=${bateria.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW)} " +
            "calor=${energia.currentThermalStatus} tela=${energia.isInteractive} " +
            "cancelador=$aec video=[${video?.resumo ?: "não"}] " +
            n.filterKeys { it != "pessoas" }.entries.joinToString(" ")
    }

    /** Se o cancelador do aparelho existe e está ligado na sessão do microfone. */
    private fun eco(sessao: Int): String {
        if (!AcousticEchoCanceler.isAvailable()) return "não existe"
        return try {
            val aec = AcousticEchoCanceler.create(sessao) ?: return "não abriu"
            (if (aec.enabled) "ligado" else "desligado").also { aec.release() }
        } catch (e: RuntimeException) {
            "erro ${e.message}"
        }
    }

    private fun encerrar() {
        redes.unregisterNetworkCallback(aviso)
        Nativo.sair()
        audio.mode = AudioManager.MODE_NORMAL
        if (Build.VERSION.SDK_INT >= 31) audio.clearCommunicationDevice()
        if (acordado.isHeld) acordado.release()
        Relatorio.anotar("saiu")
        ativa = false
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun notificacao(): Notification {
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel("chamada", "Chamada", NotificationManager.IMPORTANCE_LOW),
        )
        val abrir = PendingIntent.getActivity(
            this, 0, Intent(this, TelaPrincipal::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val sair = PendingIntent.getService(
            this, 1, Intent(this, javaClass).setAction(SAIR), PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, "chamada")
            .setSmallIcon(android.R.drawable.sym_call_outgoing)
            .setContentTitle("Na sala de voz")
            .setOngoing(true)
            .setContentIntent(abrir)
            .addAction(Notification.Action.Builder(null, "Sair", sair).build())
            .build()
    }

    companion object {
        const val ENTRAR = "entrar"
        const val SAIR = "sair"
        const val SALA = "sala"

        @Volatile var ativa = false
        /** Por que a chamada acabou sem a pessoa pedir. */
        @Volatile var motivo: String? = null
        /** 0 aparelho, 1 Call, 2 nenhum. */
        @Volatile var eco = 0
        @Volatile var video: Video? = null

        fun altoFalante(contexto: Context, alto: Boolean) {
            val audio = contexto.getSystemService(AudioManager::class.java)
            if (Build.VERSION.SDK_INT >= 31) {
                val tipo = if (alto) {
                    AudioDeviceInfo.TYPE_BUILTIN_SPEAKER
                } else {
                    AudioDeviceInfo.TYPE_BUILTIN_EARPIECE
                }
                audio.availableCommunicationDevices.firstOrNull { it.type == tipo }
                    ?.let(audio::setCommunicationDevice)
            } else {
                @Suppress("DEPRECATION")
                audio.isSpeakerphoneOn = alto
            }
            Relatorio.anotar(if (alto) "saída: alto-falante" else "saída: ouvido")
        }
    }
}
