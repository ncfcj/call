package br.com.callserver.app

import android.media.MediaCodec
import android.media.MediaCodecInfo.VideoCapabilities
import android.media.MediaFormat
import android.os.Build
import android.os.SystemClock
import android.util.Log
import android.view.Surface
import androidx.compose.ui.unit.IntSize
import kotlin.concurrent.thread
import uniffi.call_mobile.Frame
import uniffi.call_mobile.Video

/**
 * Decodifica um vídeo direto na superfície, no menor atraso que o aparelho der. `onSize` diz o
 * tamanho da imagem quando a primeira chega; `onFail`, que este celular não dá conta dela. Os dois
 * vêm de outra thread.
 */
class Player(
    private val surface: Surface,
    private val video: Video,
    private val onSize: (IntSize) -> Unit,
    private val onFail: () -> Unit,
) {
    @Volatile private var over = false
    private val thread = thread(name = "video") { video.use { run() } }

    /** Volta com a superfície já solta: depois disto, o Android pode destruí-la. */
    fun close() {
        over = true
        thread.join()
    }

    private fun run() {
        var failures = 0
        while (!over) {
            try {
                decode { failures = 0 }
            } catch (failed: RuntimeException) {
                if (over) return
                Log.w("call", "o decodificador falhou", failed)
                failures += 1
                if (failures == MOST_FAILURES) return onFail()
                Thread.sleep(PAUSE_MS)
                video.restart()
            }
        }
    }

    private fun decode(onPicture: () -> Unit) {
        val codec = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        try {
            codec.configure(codec.format(), surface, null, 0)
            codec.start()
            codec.play(onPicture)
        } finally {
            codec.release()
        }
    }

    /** O tamanho de verdade vem no próprio vídeo; aqui vai o maior que pode aparecer. */
    private fun MediaCodec.format(): MediaFormat {
        val video = codecInfo.getCapabilitiesForType(MediaFormat.MIMETYPE_VIDEO_AVC).videoCapabilities
        val most = SIZES.find { video?.fits(it) == true } ?: SIZES.last()
        val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, 1920, 1080)
        format.setInteger(MediaFormat.KEY_MAX_WIDTH, most.width)
        format.setInteger(MediaFormat.KEY_MAX_HEIGHT, most.height)
        format.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, most.width * most.height / 2)
        format.setInteger(MediaFormat.KEY_PRIORITY, 0)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            format.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
        }
        return format
    }

    private fun VideoCapabilities.fits(size: IntSize) = isSizeSupported(size.width, size.height)

    private fun MediaCodec.play(onPicture: () -> Unit) {
        var held: Frame? = null
        // Quando entrou o quadro mais novo que ainda não saiu; 0 é nenhum.
        var fed = 0L
        while (!over) {
            // Com um quadro lá dentro, mostrá-lo vem antes de esperar o próximo.
            val frame = held ?: video.next(if (fed == 0L) IDLE_MS else 0u)
            held = frame
            if (frame != null) {
                val slot = dequeueInputBuffer(WAIT_US)
                if (slot >= 0) {
                    checkNotNull(getInputBuffer(slot)).put(frame.data)
                    queueInputBuffer(slot, 0, frame.data.size, frame.timeUs, 0)
                    fed = SystemClock.uptimeMillis()
                    held = null
                }
            }
            if (fed == 0L) continue
            if (show()) {
                fed = 0
                onPicture()
            } else if (SystemClock.uptimeMillis() - fed > LOST_MS) {
                // Um quadro que não vira imagem não devolve nada.
                fed = 0
            }
        }
    }

    /** Mostra só a imagem mais nova das que estão prontas: as outras já passaram. */
    private fun MediaCodec.show(): Boolean {
        val info = MediaCodec.BufferInfo()
        var newest = -1
        while (true) {
            val slot = dequeueOutputBuffer(info, if (newest < 0) WAIT_US else 0)
            when {
                slot == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> onSize(outputFormat.pictureSize())
                slot >= 0 -> {
                    if (newest >= 0) releaseOutputBuffer(newest, false)
                    newest = slot
                }
                slot == MediaCodec.INFO_TRY_AGAIN_LATER -> break
            }
        }
        if (newest >= 0) releaseOutputBuffer(newest, true)
        return newest >= 0
    }

    private companion object {
        val SIZES = listOf(IntSize(3840, 2160), IntSize(2560, 1440), IntSize(1920, 1080))
        const val MOST_FAILURES = 4
        const val PAUSE_MS = 300L
        const val IDLE_MS = 50u
        const val WAIT_US = 2_000L
        const val LOST_MS = 500L
    }
}

/** O decodificador arredonda o tamanho para cima; a imagem é o recorte. */
fun MediaFormat.pictureSize(): IntSize {
    val cropped = containsKey("crop-right") && containsKey("crop-bottom")
    return if (cropped) {
        IntSize(
            getInteger("crop-right") - getInteger("crop-left") + 1,
            getInteger("crop-bottom") - getInteger("crop-top") + 1,
        )
    } else {
        IntSize(getInteger(MediaFormat.KEY_WIDTH), getInteger(MediaFormat.KEY_HEIGHT))
    }
}
