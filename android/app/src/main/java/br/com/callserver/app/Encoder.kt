package br.com.callserver.app

import android.media.MediaCodec
import android.media.MediaCodecInfo.CodecCapabilities
import android.media.MediaCodecInfo.EncoderCapabilities
import android.media.MediaFormat
import android.os.Bundle
import android.os.Handler
import android.view.Surface
import androidx.compose.ui.unit.IntSize
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import uniffi.call_mobile.Take

/**
 * O codificador H.264 do aparelho. O que se desenha em [surface] sai por `onFrame`, um quadro por
 * vez; `onFail` diz que ele parou. Os dois vêm na thread de `handler`.
 */
class Encoder private constructor(
    private val codec: MediaCodec,
    handler: Handler,
    val size: IntSize,
    private val onFrame: (ByteArray) -> Unit,
    private val onFail: (Exception) -> Unit,
) {
    private val most: Int = rate(size)
    private var bits: Int = most

    /** Os parâmetros do vídeo, que vêm uma vez só; quem chega depois precisa deles na chave. */
    private var head = ByteArray(0)
    val surface: Surface

    init {
        codec.setCallback(Output(), handler)
        codec.configure(format(), null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        surface = codec.createInputSurface()
        codec.start()
    }

    /** Antes de desenhar um quadro. */
    fun prepare(take: Take) {
        val changes = Bundle()
        val next = min(most, take.mostBits?.toInt() ?: most)
        // Uma troca de 2% não vale o pedido.
        if (next != bits && (next == most || abs(next - bits) > bits / 50)) {
            bits = next
            changes.putInt(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, next)
        }
        if (take.key) changes.putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0)
        if (!changes.isEmpty) codec.setParameters(changes)
    }

    fun release() {
        codec.release()
        surface.release()
    }

    private fun format(): MediaFormat {
        val format = MediaFormat.createVideoFormat(AVC, size.width, size.height)
        format.setInteger(MediaFormat.KEY_COLOR_FORMAT, CodecCapabilities.COLOR_FormatSurface)
        format.setInteger(MediaFormat.KEY_BIT_RATE, most)
        val modes = codec.codecInfo.getCapabilitiesForType(AVC).encoderCapabilities
        val steady = EncoderCapabilities.BITRATE_MODE_CBR
        if (modes.isBitrateModeSupported(steady)) {
            format.setInteger(MediaFormat.KEY_BITRATE_MODE, steady)
        }
        format.setInteger(MediaFormat.KEY_FRAME_RATE, FPS)
        // Um quadro-chave só quando alguém pede: um a cada poucos segundos gastaria a rede à toa.
        format.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 3600)
        // O perfil fica o padrão do Android, o Baseline. Sem quadros B, que atrasam.
        format.setInteger(MediaFormat.KEY_MAX_B_FRAMES, 0)
        format.setInteger(MediaFormat.KEY_LATENCY, 1)
        format.setInteger(MediaFormat.KEY_PRIORITY, 0)
        format.setInteger(MediaFormat.KEY_COLOR_STANDARD, MediaFormat.COLOR_STANDARD_BT709)
        format.setInteger(MediaFormat.KEY_COLOR_RANGE, MediaFormat.COLOR_RANGE_LIMITED)
        format.setInteger(MediaFormat.KEY_COLOR_TRANSFER, MediaFormat.COLOR_TRANSFER_SDR_VIDEO)
        return format
    }

    private inner class Output : MediaCodec.Callback() {
        override fun onOutputBufferAvailable(
            codec: MediaCodec, index: Int, info: MediaCodec.BufferInfo,
        ) {
            val data = ByteArray(info.size)
            codec.getOutputBuffer(index)?.apply {
                position(info.offset)
                get(data)
            }
            codec.releaseOutputBuffer(index, false)
            when {
                info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0 -> head = data
                data.isEmpty() -> {}
                info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0 -> onFrame(withHead(head, data))
                else -> onFrame(data)
            }
        }

        override fun onError(codec: MediaCodec, failed: MediaCodec.CodecException) = onFail(failed)
        override fun onInputBufferAvailable(codec: MediaCodec, index: Int) = Unit
        override fun onOutputFormatChanged(codec: MediaCodec, format: MediaFormat) = Unit
    }

    companion object {
        const val FPS = 30
        private const val AVC = MediaFormat.MIMETYPE_VIDEO_AVC
        private val LONGEST = listOf(1920, 1280, 960, 640)

        /** A regra do computador: 0,05 bit por pixel por quadro, uns 3 Mbps em 1080p. */
        private fun rate(size: IntSize): Int = size.width * size.height / 20 * FPS

        /**
         * Abre no maior tamanho de `picture` que o aparelho aguenta, sem passar de `most` no lado
         * maior.
         */
        fun open(
            picture: IntSize,
            most: Int,
            handler: Handler,
            onFrame: (ByteArray) -> Unit,
            onFail: (Exception) -> Unit,
        ): Encoder {
            var why: Exception? = null
            for (longest in LONGEST.filter { it <= most }) {
                val codec = MediaCodec.createEncoderByType(AVC)
                try {
                    val size = shrink(picture, longest)
                    val video = codec.codecInfo.getCapabilitiesForType(AVC).videoCapabilities
                    check(video.areSizeAndRateSupported(size.width, size.height, FPS.toDouble())) {
                        "o aparelho não codifica ${size.width}x${size.height}"
                    }
                    return Encoder(codec, handler, size, onFrame, onFail)
                } catch (failed: RuntimeException) {
                    codec.release()
                    why = failed
                }
            }
            throw IllegalStateException("nenhum tamanho serve", why)
        }

        /** O tamanho seguinte, para tentar quando este falhou. */
        fun below(size: IntSize) = LONGEST.find { it < max(size.width, size.height) }
    }
}

/** `picture` com o lado maior até `longest`, nas mesmas proporções e com lados pares. */
fun shrink(picture: IntSize, longest: Int): IntSize {
    val largest = max(picture.width, picture.height)
    if (largest <= longest) return IntSize(picture.width / 2 * 2, picture.height / 2 * 2)
    fun side(length: Int) = (length.toLong() * longest / largest / 2 * 2).toInt()
    return IntSize(side(picture.width), side(picture.height))
}

/** Alguns aparelhos já põem os parâmetros (NAL 7) na frente do quadro-chave. */
fun withHead(head: ByteArray, key: ByteArray): ByteArray {
    val start = key.indexOfFirst { it.toInt() == 1 } + 1
    return if (key.getOrElse(start) { 0 }.toInt() and 0x1f == 7) key else head + key
}
