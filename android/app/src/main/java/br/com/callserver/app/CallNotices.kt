package br.com.callserver.app

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioAttributes
import android.media.RingtoneManager
import androidx.core.app.NotificationCompat
import androidx.core.app.Person as Contact
import uniffi.call_mobile.Call
import uniffi.call_mobile.CallPhase
import uniffi.call_mobile.Person

/** Os avisos da chamada na barra do Android: quem liga, e a que está em andamento. */
class CallNotices(private val context: Context) {
    private val manager = context.getSystemService(NotificationManager::class.java)

    init {
        // Um canal por assunto: a pessoa escolhe o som de cada um nas configurações do Android.
        val ring = NotificationChannel(RINGING, "Alguém ligando", NotificationManager.IMPORTANCE_HIGH)
        ring.setSound(
            RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE),
            AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION_RINGTONE)
                .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build(),
        )
        ring.enableVibration(true)
        ring.vibrationPattern = longArrayOf(0, 1_000, 1_000)
        val going =
            NotificationChannel(ONGOING, "Chamada em andamento", NotificationManager.IMPORTANCE_LOW)
        manager.createNotificationChannels(listOf(ring, going))
    }

    /** Toca o aviso de quem liga, ou o tira com `null`. */
    fun ring(caller: Person?) {
        if (caller == null) {
            manager.cancel(RINGING_ID)
            return
        }
        val granted = context.checkSelfPermission(Manifest.permission.USE_FULL_SCREEN_INTENT) ==
            PackageManager.PERMISSION_GRANTED
        val screen = screen(CallAsk.Show)
        val style = NotificationCompat.CallStyle.forIncomingCall(
            contact(caller.name), button(DECLINE), screen(CallAsk.Answer),
        )
        val notice = base(RINGING, caller.name).setStyle(style)
            .setContentText("Ligando para você")
            .setFullScreenIntent(screen, granted)
            .setTimeoutAfter(RING_MS)
            .build()
        // Toca até a pessoa responder, como um telefone.
        notice.flags = notice.flags or Notification.FLAG_INSISTENT
        manager.notify(RINGING_ID, notice)
    }

    /** O aviso fixo da chamada, que o serviço carrega. */
    fun ongoing(call: Call?): Notification {
        val title = call?.title ?: "Chamada"
        val style = NotificationCompat.CallStyle.forOngoingCall(contact(title), button(HANG_UP))
        val notice = base(ONGOING, title).setStyle(style).setOngoing(true)
            .setContentText(call?.status() ?: "Encerrando…")
            // Não espera os 10 s que o Android daria a um serviço comum.
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
        val since = call?.sinceMs
        if (call?.phase == CallPhase.LIVE && since != null) {
            notice.setWhen(since).setUsesChronometer(true).setShowWhen(true)
        }
        if (call != null) {
            val label = if (call.muted) "Ligar o microfone" else "Silenciar"
            val icon = if (call.muted) R.drawable.ic_mic else R.drawable.ic_mic_off
            notice.addAction(icon, label, button(MUTE))
        }
        return notice.build()
    }

    private fun base(channel: String, title: String) = NotificationCompat.Builder(context, channel)
        .setSmallIcon(R.drawable.ic_call)
        .setContentTitle(title)
        .setContentIntent(screen(CallAsk.Show))
        .setCategory(NotificationCompat.CATEGORY_CALL)
        .setPriority(NotificationCompat.PRIORITY_HIGH)

    private fun contact(name: String) =
        Contact.Builder().setName(name.ifBlank { "Chamada" }).setImportant(true).build()

    /** Abre o app: atender por aqui dá a ele o direito de usar o microfone. */
    private fun screen(ask: CallAsk) = PendingIntent.getActivity(
        context, ask.ordinal,
        Intent(context, MainActivity::class.java).setAction(ask.name)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    private fun button(action: String) = PendingIntent.getBroadcast(
        context, 0, Intent(context, CallButtons::class.java).setAction(action),
        PendingIntent.FLAG_IMMUTABLE,
    )

    companion object {
        const val ONGOING_ID = 1
        const val RINGING_ID = 2
        const val DECLINE = "recusar"
        const val HANG_UP = "desligar"
        const val MUTE = "mudo"
        private const val RINGING = "ligando"
        private const val ONGOING = "chamada"

        /** Se o aviso do fim não chegar, o toque para sozinho. */
        private const val RING_MS = 40_000L
    }
}

/** Os botões dos avisos que não precisam do app na tela. */
class CallButtons : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val app = (context.applicationContext as CallApplication).store.app
        when (intent.action) {
            CallNotices.DECLINE -> app.declineCall()
            CallNotices.HANG_UP -> app.hangUp()
            CallNotices.MUTE -> app.toggleMute()
        }
    }
}

/** O que está acontecendo, em poucas palavras. */
fun Call.status() = when (phase) {
    CallPhase.OUTGOING -> "Chamando…"
    CallPhase.JOINING -> "Conectando…"
    CallPhase.LIVE -> if (place.isEmpty()) "Em chamada" else place
    CallPhase.HELD -> "Em espera, por causa de outra ligação"
    CallPhase.RECONNECTING -> "Reconectando…"
    CallPhase.OFFLINE -> "Sem internet. Esperando ela voltar…"
}
