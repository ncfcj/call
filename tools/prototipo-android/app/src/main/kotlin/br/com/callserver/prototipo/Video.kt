package br.com.callserver.prototipo

import android.media.MediaCodec
import android.media.MediaFormat
import android.os.Build
import android.view.Surface
import java.util.concurrent.atomic.AtomicBoolean

/** Decodifica a tela assistida direto na superfície, no menor atraso que o aparelho der. */
class Video(private val superficie: Surface, private val tamanho: (Int, Int) -> Unit) {
    private val parar = AtomicBoolean(false)
    private val thread = Thread(::rodar, "video").apply { start() }

    @Volatile var resumo = "sem imagem"
        private set

    fun fechar() {
        parar.set(true)
        thread.join()
    }

    private fun rodar() {
        while (!parar.get()) {
            try {
                decodificar()
            } catch (e: IllegalStateException) {
                Relatorio.anotar("vídeo: o decodificador falhou (${e.message}); recomeçando")
                Thread.sleep(500)
            }
        }
    }

    private fun abrir(): MediaCodec {
        val codec = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        // O tamanho de verdade vem no próprio vídeo (SPS); este é só o ponto de partida.
        val formato = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, 1920, 1080)
        formato.setInteger(MediaFormat.KEY_MAX_WIDTH, 3840)
        formato.setInteger(MediaFormat.KEY_MAX_HEIGHT, 2160)
        formato.setInteger(MediaFormat.KEY_MAX_INPUT_SIZE, 4 * 1024 * 1024)
        formato.setInteger(MediaFormat.KEY_PRIORITY, 0)
        if (Build.VERSION.SDK_INT >= 30) formato.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
        try {
            codec.configure(formato, superficie, null, 0)
            codec.start()
        } catch (e: RuntimeException) {
            codec.release()
            throw IllegalStateException(e.message, e)
        }
        return codec
    }

    private fun decodificar() {
        val codec = abrir()
        Relatorio.anotar("vídeo: decodificador ${codec.name}")
        try {
            Nativo.pedirQuadroChave()
            laco(codec)
        } finally {
            codec.release()
        }
    }

    private fun laco(codec: MediaCodec) {
        val info = MediaCodec.BufferInfo()
        val tempo = LongArray(1)
        val entrou = HashMap<Long, Long>()
        var mostrados = 0
        var soma = 0L
        var maior = 0L
        var desde = System.nanoTime()
        var pendente: ByteArray? = null
        while (!parar.get()) {
            // Com um quadro no decodificador, não espera pelo próximo: a prioridade é mostrá-lo.
            val novo = pendente ?: Nativo.quadro(tempo, if (entrou.isEmpty()) 100 else 0)
            if (novo != null) {
                val i = codec.dequeueInputBuffer(2_000)
                if (i >= 0) {
                    checkNotNull(codec.getInputBuffer(i)).put(novo)
                    entrou[tempo[0]] = System.nanoTime()
                    codec.queueInputBuffer(i, 0, novo.size, tempo[0], 0)
                    pendente = null
                } else {
                    pendente = novo
                }
            }
            while (true) {
                val o = codec.dequeueOutputBuffer(info, if (entrou.isEmpty()) 0 else 1_000)
                if (o == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED) {
                    val f = codec.outputFormat
                    val (l, a) = recorte(f)
                    Relatorio.anotar("vídeo: tamanho ${l}x$a")
                    tamanho(l, a)
                } else if (o >= 0) {
                    codec.releaseOutputBuffer(o, true)
                    mostrados++
                    entrou.remove(info.presentationTimeUs)?.let {
                        val levou = System.nanoTime() - it
                        soma += levou
                        maior = maxOf(maior, levou)
                    }
                    // Um quadro sem imagem não devolve nada: não fica esperando para sempre.
                    entrou.keys.removeAll { it < info.presentationTimeUs }
                } else {
                    break
                }
            }
            val agora = System.nanoTime()
            // Entrou e não saiu em 1 s: não vem mais.
            entrou.values.removeAll { agora - it > 1_000_000_000 }
            if (agora - desde >= 1_000_000_000) {
                val fps = mostrados * 1e9 / (agora - desde)
                val media = if (mostrados > 0) soma / mostrados / 1e6 else 0.0
                resumo = "%.0f fps, decodifica em %.1f ms (pior %.1f)".format(fps, media, maior / 1e6)
                mostrados = 0
                soma = 0
                maior = 0
                desde = agora
            }
        }
    }

    private fun recorte(f: MediaFormat): Pair<Int, Int> =
        if (f.containsKey("crop-right") && f.containsKey("crop-bottom")) {
            f.getInteger("crop-right") - f.getInteger("crop-left") + 1 to
                f.getInteger("crop-bottom") - f.getInteger("crop-top") + 1
        } else {
            f.getInteger(MediaFormat.KEY_WIDTH) to f.getInteger(MediaFormat.KEY_HEIGHT)
        }
}
