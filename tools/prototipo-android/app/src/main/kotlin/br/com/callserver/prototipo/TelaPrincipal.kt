package br.com.callserver.prototipo

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.view.WindowManager
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import kotlin.concurrent.thread

class TelaPrincipal : Activity() {
    private val tela = Handler(Looper.getMainLooper())
    private lateinit var corpo: LinearLayout
    private var numeros: TextView? = null
    private var salas: List<Sala> = emptyList()
    private var naChamada = false

    private val atualizar = object : Runnable {
        override fun run() {
            if (naChamada && !ServicoDaChamada.ativa) {
                mostrarSalas(ServicoDaChamada.motivo)
            } else {
                numeros?.text = resumo()
            }
            tela.postDelayed(this, 500)
        }
    }

    override fun onCreate(estado: Bundle?) {
        super.onCreate(estado)
        corpo = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val rolagem = ScrollView(this).apply { addView(corpo) }
        val margem = (16 * resources.displayMetrics.density).toInt()
        rolagem.setPadding(margem, margem, margem, margem)
        if (Build.VERSION.SDK_INT >= 30) {
            // O Android 15 desenha o app por baixo das barras do sistema e do teclado.
            rolagem.setOnApplyWindowInsetsListener { v, i ->
                val b = i.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime())
                v.setPadding(margem + b.left, margem + b.top, margem + b.right, margem + b.bottom)
                i
            }
        }
        setContentView(rolagem)
        val faltam = buildList {
            add(Manifest.permission.RECORD_AUDIO)
            if (Build.VERSION.SDK_INT >= 33) add(Manifest.permission.POST_NOTIFICATIONS)
        }.filter { checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED }
        if (faltam.isNotEmpty()) requestPermissions(faltam.toTypedArray(), 1)
        if (ServicoDaChamada.ativa) mostrarChamada() else mostrarEntrada(null)
        entrarDireto()
    }

    /** Só no build de depuração: entra num Nexus local, sem conta (o teste no emulador). */
    private fun entrarDireto() {
        if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE == 0) return
        val url = intent.getStringExtra("url") ?: return
        Api.direto = url to checkNotNull(intent.getStringExtra("token"))
        salas = listOf(Sala("teste", "Sala de teste"))
        mostrarSalas(null)
    }

    override fun onStart() {
        super.onStart()
        tela.post(atualizar)
    }

    override fun onStop() {
        tela.removeCallbacks(atualizar)
        super.onStop()
    }

    private fun limpar(erro: String?) {
        corpo.removeAllViews()
        numeros = null
        naChamada = false
        window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        erro?.let(::texto)
    }

    private fun texto(t: String) = TextView(this).apply {
        text = t
        setTextIsSelectable(true)
        corpo.addView(this, MATCH_PARENT, WRAP_CONTENT)
    }

    private fun botao(t: String, acao: (Button) -> Unit) = Button(this).apply {
        text = t
        isAllCaps = false
        minHeight = (48 * resources.displayMetrics.density).toInt()
        setOnClickListener { acao(this) }
        corpo.addView(this, MATCH_PARENT, WRAP_CONTENT)
    }

    private fun campo(dica: String, tipo: Int) = EditText(this).apply {
        hint = dica
        inputType = InputType.TYPE_CLASS_TEXT or tipo
        isSingleLine = true
        corpo.addView(this, MATCH_PARENT, WRAP_CONTENT)
    }

    private fun mostrarEntrada(erro: String?) {
        limpar(erro)
        texto("Protótipo de teste do Call. Use uma conta diferente da que está aberta no PC.")
        val login = campo("Login", InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS)
        val senha = campo("Senha", InputType.TYPE_TEXT_VARIATION_PASSWORD)
        botao("Entrar") { b ->
            b.isEnabled = false
            thread {
                val erroNovo = runCatching {
                    Api.entrar(login.text.toString().trim(), senha.text.toString())
                    salas = Api.salas()
                }.exceptionOrNull()
                tela.post {
                    if (erroNovo == null) mostrarSalas(null) else {
                        mostrarEntrada("Não entrou: ${erroNovo.message}")
                    }
                }
            }
        }
        texto(Relatorio.decodificadores())
    }

    private fun mostrarSalas(erro: String?) {
        limpar(erro)
        if (salas.isEmpty()) texto("Esta conta não tem nenhuma sala de voz.")
        for (sala in salas) {
            botao(sala.nome) {
                if (checkSelfPermission(Manifest.permission.RECORD_AUDIO)
                    != PackageManager.PERMISSION_GRANTED
                ) {
                    requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 1)
                    return@botao
                }
                ServicoDaChamada.motivo = null
                // Já conta como ativa: o serviço demora um instante para começar.
                ServicoDaChamada.ativa = true
                startForegroundService(
                    Intent(this, ServicoDaChamada::class.java)
                        .setAction(ServicoDaChamada.ENTRAR)
                        .putExtra(ServicoDaChamada.SALA, sala.id),
                )
                mostrarChamada()
            }
        }
        botaoDoRelatorio()
    }

    private fun botaoDoRelatorio() = botao("Salvar relatório em Downloads") { b ->
        b.text = runCatching { "Salvo: ${Relatorio.salvar(this)}" }
            .getOrElse { "Não salvou: ${it.message}" }
    }

    private fun mostrarChamada() {
        limpar(null)
        naChamada = true
        var mudo = false
        var alto = true
        var assiste = false
        botao("Microfone: aberto") { b ->
            mudo = !mudo
            Nativo.mudo(mudo)
            b.text = if (mudo) "Microfone: fechado" else "Microfone: aberto"
        }
        botao("Som: alto-falante") { b ->
            alto = !alto
            ServicoDaChamada.altoFalante(this, alto)
            b.text = if (alto) "Som: alto-falante" else "Som: ouvido"
        }
        val nomes = listOf("do aparelho", "do Call", "nenhum")
        botao("Cancelar eco: ${nomes[ServicoDaChamada.eco]}") { b ->
            val novo = (ServicoDaChamada.eco + 1) % 3
            ServicoDaChamada.eco = novo
            b.text = "Cancelar eco: ${nomes[novo]}"
            Relatorio.anotar("eco: ${nomes[novo]}")
            thread { Nativo.eco(novo) }
        }
        val imagem = SurfaceView(this)
        botao("Assistir à tela: não") { b ->
            assiste = !assiste
            b.text = if (assiste) "Assistir à tela: sim" else "Assistir à tela: não"
            imagem.visibility = if (assiste) View.VISIBLE else View.GONE
            if (assiste) {
                window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            } else {
                window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
            thread { Nativo.assistir(assiste) }
        }
        imagem.visibility = View.GONE
        corpo.addView(imagem, MATCH_PARENT, (220 * resources.displayMetrics.density).toInt())
        imagem.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(h: SurfaceHolder) {
                ServicoDaChamada.video = Video(h.surface) { largura, altura ->
                    tela.post {
                        if (imagem.width > 0) {
                            imagem.layoutParams = imagem.layoutParams.apply {
                                height = imagem.width * altura / largura
                            }
                        }
                    }
                }
            }

            override fun surfaceChanged(h: SurfaceHolder, formato: Int, l: Int, a: Int) = Unit

            override fun surfaceDestroyed(h: SurfaceHolder) {
                ServicoDaChamada.video?.fechar()
                ServicoDaChamada.video = null
            }
        })
        botao("Sair da sala") {
            startService(
                Intent(this, ServicoDaChamada::class.java).setAction(ServicoDaChamada.SAIR),
            )
        }
        botaoDoRelatorio()
        numeros = texto("")
    }

    private fun resumo(): String {
        val n = Nativo.mapa()
        if (n.isEmpty()) return "Entrando…"
        return buildString {
            appendLine("Estado: ${n["estado"]} ${n["motivo"]}")
            appendLine("Na sala: ${n["pessoas"]}")
            appendLine("Microfone: ${n["nivel"]} (sobe quando você fala)")
            appendLine("Pacotes: ${n["enviados"]} enviados, ${n["recebidos"]} recebidos")
            appendLine("Som: microfone ${n["microfone_ms"]} ms, saída ${n["saida_ms"]} ms")
            appendLine("Perdidos: ${n["faltaram"]}, recuperados: ${n["recuperados"]}")
            if (n["tela"] == "1") {
                val mb = (n["bytes_da_tela"]?.toLongOrNull() ?: 0) / 1_000_000
                appendLine("Tela: ${ServicoDaChamada.video?.resumo} ($mb MB)")
                appendLine("Quadros: ${n["quadros"]} chegaram, ${n["quadros_jogados"]} jogados fora")
            }
            append("Áudio: ${n["audio"]}")
        }
    }
}
