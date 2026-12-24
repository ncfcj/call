package br.com.callserver.app

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInstaller
import android.content.pm.PackageInstaller.SessionParams
import android.os.Build
import android.provider.Settings
import androidx.core.content.ContextCompat
import androidx.core.content.IntentCompat
import androidx.core.net.toUri
import java.io.File
import java.io.IOException
import kotlin.concurrent.thread

/** A instalação pelo Android, por cima do app que está rodando. */
class PackageUpdate(private val context: Context) : Installer {
    private val packages = context.packageManager

    override fun allowed() = packages.canRequestPackageInstalls()

    override fun askPermission() = context.startActivity(
        Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, "package:${context.packageName}".toUri())
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
    )

    override fun install(apk: File, done: (Outcome) -> Unit) {
        // Copiar o APK para o Android leva um instante: fora da thread da tela.
        thread(name = "atualizacao") {
            try {
                commit(apk, done)
            } catch (_: IOException) {
                done(Outcome.Failed("Não há espaço no celular para instalar."))
            }
        }
    }

    private fun commit(apk: File, done: (Outcome) -> Unit) {
        val params = SessionParams(SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(context.packageName)
        params.setSize(apk.length())
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            // Um app que atualiza a si mesmo pode pular a pergunta. O Android decide se aceita.
            params.setRequireUserAction(SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val installer = packages.packageInstaller
        val id = installer.createSession(params)
        installer.openSession(id).use { session ->
            session.openWrite("call.apk", 0, apk.length()).use { output ->
                apk.inputStream().use { it.copyTo(output) }
                session.fsync(output)
            }
            session.commit(answers(id, done).intentSender)
        }
    }

    /** Ouve o que o Android responde sobre a instalação `id`. */
    private fun answers(id: Int, done: (Outcome) -> Unit): PendingIntent {
        val action = "${context.packageName}.ATUALIZACAO.$id"
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                val status = intent.getIntExtra(
                    PackageInstaller.EXTRA_STATUS,
                    PackageInstaller.STATUS_FAILURE,
                )
                if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                    IntentCompat
                        .getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java)
                        ?.let { context.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
                    return
                }
                context.unregisterReceiver(this)
                outcome(status)?.let(done)
            }
        }
        ContextCompat.registerReceiver(
            context,
            receiver,
            IntentFilter(action),
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )
        // Mutável porque o Android põe a resposta dentro dele; só este app o recebe.
        val mutable =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
        return PendingIntent.getBroadcast(
            context,
            id,
            Intent(action).setPackage(context.packageName),
            PendingIntent.FLAG_UPDATE_CURRENT or mutable,
        )
    }

    companion object {
        /** `null` quando deu certo: o Android já está trocando o app. */
        fun outcome(status: Int): Outcome? = when (status) {
            PackageInstaller.STATUS_SUCCESS -> null
            PackageInstaller.STATUS_FAILURE_ABORTED -> Outcome.Cancelled
            PackageInstaller.STATUS_FAILURE_BLOCKED -> Outcome.Failed(
                "O celular bloqueou a instalação. Num Samsung, desligue o Bloqueador automático " +
                    "em Configurações > Segurança e privacidade.",
            )
            PackageInstaller.STATUS_FAILURE_STORAGE ->
                Outcome.Failed("Não há espaço no celular para instalar.")
            PackageInstaller.STATUS_FAILURE_CONFLICT,
            PackageInstaller.STATUS_FAILURE_INCOMPATIBLE,
            PackageInstaller.STATUS_FAILURE_INVALID,
            -> Outcome.Failed("O Android recusou esta versão. Baixe o app de novo pelo GitHub.")
            else -> Outcome.Failed("O Android não conseguiu instalar.")
        }
    }
}
