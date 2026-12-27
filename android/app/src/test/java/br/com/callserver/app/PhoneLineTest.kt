package br.com.callserver.app

import android.os.Looper
import android.telecom.CallAudioState
import android.telecom.CallAudioState.ROUTE_EARPIECE
import android.telecom.CallAudioState.ROUTE_SPEAKER
import android.telecom.Connection
import android.telecom.TelecomManager
import kotlinx.coroutines.Job
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import uniffi.call_mobile.Call
import uniffi.call_mobile.CallPhase

/** A linha com o Core-Telecom de verdade; o Robolectric só simula o telefone até o Android 13. */
@RunWith(RobolectricTestRunner::class)
@Config(application = android.app.Application::class, sdk = [33])
class PhoneLineTest {
    private val context = RuntimeEnvironment.getApplication()
    private val phone = shadowOf(context.getSystemService(TelecomManager::class.java))
    private val calls = MutableStateFlow<Call?>(null)
    private val line = PhoneLine(context, FakeApp())
    private val scope = MainScope()
    private lateinit var held: Job

    @After
    fun close() = scope.cancel()

    private fun idle() = shadowOf(Looper.getMainLooper()).idle()

    private fun enter(channel: String): Connection {
        val call = Call(
            channel, "Sala", "Turma", null, CallPhase.LIVE, 0, emptyList(),
            muted = false, deafened = false,
        )
        calls.value = call
        held = scope.launch { line.hold(call, calls) }
        idle()
        return phone.allowOutgoingCall(phone.lastOutgoingCall)!!.also { idle() }
    }

    private fun leave() {
        calls.value = null
        idle()
    }

    @Suppress("DEPRECATION")
    private fun Connection.soundBy(route: Int) {
        onCallAudioStateChanged(CallAudioState(false, route, ROUTE_EARPIECE or ROUTE_SPEAKER))
        idle()
    }

    @Test
    fun `desligar solta a linha, e a proxima chamada tem a dela`() {
        enter("a").soundBy(ROUTE_SPEAKER)
        assertEquals(Outlet.Kind.Speaker, line.outputs.value.current?.kind)
        leave()
        // O serviço só tira o aviso, com o botão de desligar, depois disto.
        assertTrue("a linha não soltou a chamada", held.isCompleted)
        assertEquals(Outlets(), line.outputs.value)

        val second = enter("b")
        assertEquals(2, phone.allOutgoingCalls.size)
        second.soundBy(ROUTE_EARPIECE)
        assertEquals(Outlet.Kind.Ear, line.outputs.value.current?.kind)
        assertTrue(line.outputs.value.all.any { it.kind == Outlet.Kind.Speaker })
    }
}
