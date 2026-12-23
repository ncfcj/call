package br.com.callserver.prototipo

import android.content.ContentValues
import android.content.Context
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** O que o teste anotou. Sem nome de conta, senha nem token. */
object Relatorio {
    private val linhas = ArrayDeque<String>()

    @Synchronized
    fun anotar(texto: String) {
        val hora = SimpleDateFormat("HH:mm:ss.SSS", Locale.ROOT).format(Date())
        linhas.addLast("$hora $texto")
        while (linhas.size > 20_000) linhas.removeFirst()
    }

    @Synchronized
    private fun texto(): String = buildString {
        appendLine("${Build.MANUFACTURER} ${Build.MODEL}, Android ${Build.VERSION.RELEASE}")
        appendLine(decodificadores())
        linhas.forEach(::appendLine)
    }

    /** Salva em Downloads e devolve o nome do arquivo. */
    fun salvar(contexto: Context): String {
        val data = SimpleDateFormat("yyyy-MM-dd-HHmmss", Locale.ROOT).format(Date())
        val nome = "call-prototipo-$data.txt"
        val valores = ContentValues().apply {
            put(MediaStore.Downloads.DISPLAY_NAME, nome)
            put(MediaStore.Downloads.MIME_TYPE, "text/plain")
            put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS)
        }
        val r = contexto.contentResolver
        val uri = checkNotNull(r.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, valores))
        checkNotNull(r.openOutputStream(uri)).use { it.write(texto().toByteArray()) }
        return nome
    }

    /** O que o aparelho diz que decodifica em H.264. */
    fun decodificadores(): String {
        val tipo = MediaFormat.MIMETYPE_VIDEO_AVC
        return MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos
            .filter { !it.isEncoder && tipo in it.supportedTypes }
            .joinToString("\n") { info ->
                val c = info.getCapabilitiesForType(tipo)
                val video = checkNotNull(c.videoCapabilities)
                val tamanhos = listOf(1920 to 1080, 2560 to 1440, 3840 to 2160).joinToString { (l, a) ->
                    val fps = if (video.isSizeSupported(l, a)) {
                        video.getSupportedFrameRatesFor(l, a).upper.toInt()
                    } else {
                        0
                    }
                    "${a}p até $fps fps"
                }
                val rapido = Build.VERSION.SDK_INT >= 30 &&
                    c.isFeatureSupported(MediaCodecInfo.CodecCapabilities.FEATURE_LowLatency)
                "H.264 ${info.name}: hardware=${info.isHardwareAccelerated}, " +
                    "baixa latência=$rapido, $tamanhos"
            }
    }
}
