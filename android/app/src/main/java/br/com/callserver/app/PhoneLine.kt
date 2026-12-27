package br.com.callserver.app

import android.content.Context
import android.media.AudioManager
import android.net.Uri
import android.telecom.DisconnectCause
import android.util.Log
import androidx.core.telecom.CallAttributesCompat
import androidx.core.telecom.CallControlResult
import androidx.core.telecom.CallControlScope
import androidx.core.telecom.CallEndpointCompat
import androidx.core.telecom.CallsManager
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.launch
import uniffi.call_mobile.Call
import uniffi.call_mobile.CallAppInterface
import uniffi.call_mobile.CallPhase

/** Por onde o som da chamada sai. */
data class Outlet(val id: String, val name: String, val kind: Kind) {
    enum class Kind(val label: String, val icon: Int) {
        Ear("Ouvido", R.drawable.ic_call),
        Speaker("Alto-falante", R.drawable.ic_speaker),
        Bluetooth("Bluetooth", R.drawable.ic_bluetooth),
        Headset("Fone com fio", R.drawable.ic_voice),
    }
}

data class Outlets(val all: List<Outlet> = emptyList(), val current: Outlet? = null)

/**
 * A chamada do ponto de vista do telefone. O sistema passa a saber dela: o botão do fone, o carro e
 * o relógio funcionam, uma ligação da operadora a põe em espera, e o som troca de saída sozinho
 * quando um fone conecta.
 */
class PhoneLine(private val context: Context, private val app: CallAppInterface) {
    private val outlets = MutableStateFlow(Outlets())
    val outputs: StateFlow<Outlets> = outlets
    private var control: CallControlScope? = null
    private var endpoints: List<CallEndpointCompat> = emptyList()

    /** Fica com a linha até `call` acabar em `calls`. */
    suspend fun hold(call: Call, calls: Flow<Call?>) {
        try {
            attach(call, calls)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (refused: Exception) {
            // Alguns aparelhos recusam (sem telefonia, conta de trabalho): a chamada segue sem eles.
            Log.w(TAG, "o sistema não aceitou a chamada", refused)
            alone(call, calls)
        } finally {
            control = null
            outlets.value = Outlets()
        }
    }

    private suspend fun attach(call: Call, calls: Flow<Call?>) {
        val manager = CallsManager(context)
        manager.registerAppWithTelecom(
            CallsManager.CAPABILITY_BASELINE or CallsManager.CAPABILITY_SUPPORTS_VIDEO_CALLING,
        )
        val attributes = CallAttributesCompat(
            call.title,
            Uri.fromParts("call", call.channel, null),
            CallAttributesCompat.DIRECTION_OUTGOING,
            // É por aqui que o Android escolhe a saída sem fone nenhum: alto-falante na de vídeo e
            // ouvido na de voz. Num canal o celular fica na mesa; na privada, no ouvido.
            if (call.person == null) CallAttributesCompat.CALL_TYPE_VIDEO_CALL
            else CallAttributesCompat.CALL_TYPE_AUDIO_CALL,
        )
        manager.addCall(
            attributes,
            onAnswer = {},
            onDisconnect = { app.hangUp() },
            onSetActive = { app.hold(false) },
            onSetInactive = { app.hold(true) },
        ) {
            control = this
            val watching = launch {
                combine(availableEndpoints, currentCallEndpoint) { all, current ->
                    endpoints = all
                    Outlets(all.mapNotNull { it.outlet() }, current.outlet())
                }.onEach { outlets.value = it }.launchIn(this)
                // O primeiro valor é só o estado de agora; daí em diante, é alguém pedindo.
                isMuted.drop(1).onEach { app.setMuted(it) }.launchIn(this)
                // Enquanto toca do outro lado, a chamada ainda não toma o som do aparelho.
                calls.map { it?.phase }.distinctUntilChanged().onEach {
                    if (it == CallPhase.LIVE) setActive()
                }.launchIn(this)
            }
            launch {
                calls.over(call)
                // Estas leituras não acabam sozinhas, e o `addCall` espera por elas: sem parar aqui,
                // a linha ficaria presa a esta chamada, e a próxima, sem saída de som para escolher.
                watching.cancel()
                disconnect(DisconnectCause(DisconnectCause.LOCAL))
            }
        }
    }

    /** Volta para a chamada que uma ligação da operadora deixou em espera. */
    fun resume() {
        val line = control ?: return
        line.launch {
            if (line.setActive() is CallControlResult.Success) app.hold(false)
        }
    }

    fun pick(outlet: Outlet) {
        val line = control ?: return
        val endpoint = endpoints.find { it.identifier.toString() == outlet.id } ?: return
        line.launch { line.requestEndpointChange(endpoint) }
    }

    /** Sem o sistema: o modo de chamada, que liga o cancelamento de eco, é por nossa conta. */
    private suspend fun alone(call: Call, calls: Flow<Call?>) {
        val audio = context.getSystemService(AudioManager::class.java)
        audio.mode = AudioManager.MODE_IN_COMMUNICATION
        @Suppress("DEPRECATION")
        audio.isSpeakerphoneOn = call.person == null
        try {
            calls.over(call)
        } finally {
            audio.mode = AudioManager.MODE_NORMAL
        }
    }

    private companion object {
        const val TAG = "call"
    }
}

/** Espera `call` acabar, ou outra tomar o lugar. */
private suspend fun Flow<Call?>.over(call: Call) = first { it?.channel != call.channel }

private fun CallEndpointCompat.outlet(): Outlet? {
    val kind = when (type) {
        CallEndpointCompat.TYPE_EARPIECE -> Outlet.Kind.Ear
        CallEndpointCompat.TYPE_SPEAKER -> Outlet.Kind.Speaker
        CallEndpointCompat.TYPE_BLUETOOTH -> Outlet.Kind.Bluetooth
        CallEndpointCompat.TYPE_WIRED_HEADSET -> Outlet.Kind.Headset
        else -> return null
    }
    val name = if (kind == Outlet.Kind.Bluetooth) "$name".ifBlank { kind.label } else kind.label
    return Outlet(identifier.toString(), name, kind)
}
