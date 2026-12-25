package br.com.callserver.app

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.SurfaceTexture
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import android.util.Range
import android.util.Size
import android.view.OrientationEventListener
import android.view.Surface
import androidx.annotation.MainThread
import androidx.camera.core.CameraSelector
import androidx.camera.core.CameraState
import androidx.camera.core.Preview
import androidx.camera.core.SurfaceRequest
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.lifecycle.awaitInstance
import androidx.compose.ui.unit.IntSize
import androidx.lifecycle.ProcessLifecycleOwner
import androidx.lifecycle.asFlow
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executor
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.first
import uniffi.call_mobile.Film

/** Onde a prévia aparece. `turn` é o quanto a tela está virada para a esquerda. */
class Mirror(val surface: Surface, val size: IntSize, val turn: Int)

/**
 * A câmera deste celular na chamada. A imagem sai sempre em pé, mesmo com a tela travada numa
 * posição. Fora do app, a câmera para sozinha, e volta com ele.
 */
@MainThread
class SelfCamera(private val context: Context, private val store: Store) {
    private val front = MutableStateFlow(true)
    private var studio: Studio? = null
    private var mirror: Mirror? = null

    /** Troca entre a da frente e a de trás. */
    fun flip() {
        front.value = !front.value
    }

    /** A prévia. Ao voltar com `null`, ninguém mais desenha na superfície de antes. */
    fun show(next: Mirror?) {
        mirror = next
        studio?.show(next)
    }

    /** Filma até ser cancelada. */
    suspend fun run() {
        val film = store.app.film() ?: return
        val studio = Studio(film)
        this.studio = studio
        studio.show(mirror)
        val turning = object : OrientationEventListener(context) {
            override fun onOrientationChanged(sensor: Int) {
                studio.turn = quarterTurn(sensor, studio.turn)
            }
        }
        turning.enable()
        try {
            val cameras = ProcessCameraProvider.awaitInstance(context)
            front.collectLatest { cameras.shoot(it, studio) }
        } catch (over: CancellationException) {
            throw over
        } catch (failed: Exception) {
            Log.w("call", "a câmera não abriu", failed)
            store.notice("Não consegui usar a câmera.")
            store.app.setCamera(false)
        } finally {
            turning.disable()
            this.studio = null
            studio.close()
        }
    }

    private suspend fun ProcessCameraProvider.shoot(front: Boolean, studio: Studio) {
        val wanted = if (front) FRONT else BACK
        val side = listOf(wanted, FRONT, BACK).first(::hasCamera)
        val preview = Preview.Builder()
            .setTargetFrameRate(Range(15, Encoder.FPS))
            .setResolutionSelector(
                ResolutionSelector.Builder().setResolutionStrategy(
                    ResolutionStrategy(
                        Size(1920, 1080),
                        ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER,
                    ),
                ).build(),
            ).build()
        val sideways = getCameraInfo(side).sensorRotationDegrees % 180 != 0
        preview.setSurfaceProvider(studio.executor) { studio.film(it, side == FRONT, sideways) }
        try {
            val camera = bindToLifecycle(ProcessLifecycleOwner.get(), side, preview)
            val broken = camera.cameraInfo.cameraState.asFlow()
                .first { it.error?.type == CameraState.ErrorType.CRITICAL }
            error("a câmera parou: ${broken.error?.code}")
        } finally {
            unbindAll()
        }
    }

    private companion object {
        val FRONT: CameraSelector = CameraSelector.DEFAULT_FRONT_CAMERA
        val BACK: CameraSelector = CameraSelector.DEFAULT_BACK_CAMERA
    }
}

/** A thread que leva cada quadro da câmera à prévia e ao codificador. */
private class Studio(private val film: Film) {
    private val thread = HandlerThread("câmera").apply { start() }
    private val handler = Handler(thread.looper)
    val executor = Executor(handler::post)

    /** Quanto o aparelho está virado para a esquerda. */
    @Volatile var turn = 0

    // Daqui para baixo, só na thread.
    private val painter by lazy(LazyThreadSafetyMode.NONE) { Painter() }
    private var source: Source? = null
    private var mirror: Mirror? = null
    private var preview: Painter.Target? = null
    private var encoder: Encoder? = null
    private var input: Painter.Target? = null
    private var most = 1920
    private var last = 0L

    private class Source(
        val camera: SurfaceTexture, val texture: Int, val natural: IntSize, val front: Boolean,
    ) {
        val matrix = FloatArray(16)
    }

    /** A câmera pede onde escrever. `sideways`: o sensor está deitado no aparelho. */
    fun film(request: SurfaceRequest, front: Boolean, sideways: Boolean) {
        val (width, height) = request.resolution.width to request.resolution.height
        val natural = if (sideways) IntSize(height, width) else IntSize(width, height)
        source?.let { painter.forget(it.texture) }
        val texture = painter.texture()
        val camera = SurfaceTexture(texture)
        camera.setDefaultBufferSize(width, height)
        val next = Source(camera, texture, natural, front)
        source = next
        camera.setOnFrameAvailableListener({ if (source === next) next.arrived() }, handler)
        val surface = Surface(camera)
        // Pode vir depois de esta thread acabar.
        request.provideSurface(surface, Runnable::run) {
            surface.release()
            camera.release()
        }
        Log.i("call", "câmera: ${width}x$height, ${if (front) "da frente" else "de trás"}")
    }

    fun show(next: Mirror?) {
        val done = CountDownLatch(1)
        val asked = handler.post {
            preview?.release()
            mirror = next
            preview = next?.let { runCatching { painter.Target(it.surface, it.size) }.getOrNull() }
            done.countDown()
        }
        // Só ao tirar: o Android destrói a superfície em seguida.
        if (asked && next == null) done.await()
    }

    private fun Source.arrived() {
        painter.latest(camera, matrix)
        mirror?.let { place ->
            try {
                // A sua imagem fica como num espelho; a dos outros, não.
                preview?.draw(texture, matrix, upright(natural, place.turn, flipped = false))
            } catch (gone: IllegalStateException) {
                Log.i("call", "a prévia saiu", gone)
                preview = null
            }
        }
        try {
            encode()
        } catch (failed: RuntimeException) {
            failed(failed)
        }
    }

    private fun Source.encode() {
        val now = System.nanoTime()
        // Um pouco menos que um quadro: a câmera não é um relógio.
        if (now - last < 25_000_000) return
        val take = film.next() ?: return
        last = now
        val picture = upright(natural, turn, flipped = front)
        val wanted = shrink(picture.size, most)
        val sameShape = encoder?.let { fits(it.size, wanted) } == true
        if (!sameShape) open(picture.size)
        encoder?.prepare(take)
        input?.draw(texture, matrix, picture, now)
    }

    /** O codificador aberto serve: não é maior, e está na mesma posição. */
    private fun fits(open: IntSize, wanted: IntSize) =
        (open.width > open.height) == (wanted.width > wanted.height) && open.width <= wanted.width

    private fun open(picture: IntSize) {
        stop()
        val next = Encoder.open(picture, most, handler, film::send, ::failed)
        encoder = next
        input = painter.Target(next.surface, next.size)
        Log.i("call", "câmera: codificando em ${next.size.width}x${next.size.height}")
    }

    /** O codificador parou no meio: o próximo quadro abre outro, menor. */
    private fun failed(why: Exception) {
        Log.w("call", "o codificador falhou", why)
        encoder?.size?.let { most = Encoder.below(it) ?: it.width.coerceAtLeast(it.height) }
        stop()
        film.restart()
        // Sem isto, um aparelho que não codifica nada tentaria a cada quadro.
        last = System.nanoTime() + 1_000_000_000
    }

    private fun stop() {
        input?.release()
        input = null
        encoder?.release()
        encoder = null
    }

    fun close() {
        handler.post {
            source = null
            stop()
            preview?.release()
            painter.release()
        }
        thread.quitSafely()
    }
}

fun Context.hasCamera() =
    checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED
