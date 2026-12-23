package br.com.callserver.prototipo

/** A parte em Rust (`nativo/src/ponte.rs`). `entrar`, `sair`, `eco` e `quadro` bloqueiam. */
object Nativo {
    init {
        System.loadLibrary("prototipo_nativo")
    }

    /** Devolve vazio, ou o erro. */
    @JvmStatic external fun entrar(url: String, token: String, eco: Int): String
    @JvmStatic external fun sair()
    @JvmStatic external fun eco(eco: Int)
    @JvmStatic external fun mudo(mudo: Boolean)
    @JvmStatic external fun assistir(quer: Boolean)
    /** Linhas `nome=valor`; vazio sem chamada. */
    @JvmStatic external fun numeros(): String
    @JvmStatic external fun quadro(tempo: LongArray, esperaMs: Int): ByteArray?
    @JvmStatic external fun pedirQuadroChave()

    fun mapa(): Map<String, String> = numeros().lineSequence()
        .filter { '=' in it }
        .associate { it.substringBefore('=') to it.substringAfter('=') }
}
