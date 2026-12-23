package br.com.callserver.prototipo

import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import org.json.JSONArray
import org.json.JSONObject

data class Sala(val id: String, val nome: String)

/** O mínimo da API do Call. A sessão vive só na memória: fechar o protótipo sai da conta. */
object Api {
    const val SERVIDOR = "https://callserver.com.br"
    private var token = ""
    private var cookie = ""

    /** O endereço e o token de um Nexus local, no teste do emulador. */
    var direto: Pair<String, String>? = null

    class Erro(val status: Int, mensagem: String) : IOException(mensagem)

    fun entrar(login: String, senha: String) =
        autenticar("/auth/login", JSONObject().put("login", login).put("password", senha))

    fun salas(): List<Sala> {
        val servidores = JSONArray(pedir("GET", "/users/@me/guilds"))
        return (0 until servidores.length()).flatMap { i ->
            val s = servidores.getJSONObject(i)
            val canais = JSONArray(pedir("GET", "/guilds/${s.getString("id")}/channels"))
            (0 until canais.length()).map(canais::getJSONObject)
                .filter { it.getString("kind") == "voice" }
                .map { Sala(it.getString("id"), "${s.getString("name")} / ${it.getString("name")}") }
        }
    }

    /** O endereço e o token da sala. */
    fun tokenDaSala(sala: String): Pair<String, String> {
        direto?.let { return it }
        val r = JSONObject(pedir("POST", "/channels/$sala/voice/nexus-token"))
        return r.getString("url") to r.getString("token")
    }

    @Synchronized
    private fun autenticar(rota: String, corpo: JSONObject?) {
        token = JSONObject(chamar("POST", rota, corpo)).getString("access_token")
    }

    /** Com o token vencido (15 min), renova a sessão e tenta mais uma vez. */
    private fun pedir(metodo: String, rota: String): String = try {
        chamar(metodo, rota, null)
    } catch (e: Erro) {
        if (e.status != 401) throw e
        autenticar("/auth/refresh", null)
        chamar(metodo, rota, null)
    }

    private fun chamar(metodo: String, rota: String, corpo: JSONObject?): String {
        val c = URL(SERVIDOR + rota).openConnection() as HttpURLConnection
        try {
            c.requestMethod = metodo
            c.connectTimeout = 8_000
            c.readTimeout = 8_000
            if (rota.startsWith("/auth/")) {
                if (cookie.isNotEmpty()) c.setRequestProperty("Cookie", cookie)
            } else {
                c.setRequestProperty("Authorization", "Bearer $token")
            }
            if (metodo == "POST") {
                c.doOutput = true
                val bytes = corpo?.toString().orEmpty().toByteArray()
                if (corpo != null) c.setRequestProperty("Content-Type", "application/json")
                c.setFixedLengthStreamingMode(bytes.size)
                c.outputStream.use { it.write(bytes) }
            }
            val status = c.responseCode
            if (status !in 200..299) {
                val texto = c.errorStream?.bufferedReader()?.readText().orEmpty()
                val mensagem = runCatching { JSONObject(texto).getString("message") }.getOrNull()
                throw Erro(status, mensagem ?: "o servidor respondeu $status")
            }
            c.headerFields.entries.firstOrNull { it.key.equals("Set-Cookie", true) }?.value
                ?.firstOrNull { it.startsWith("refresh_token=") }
                ?.let { cookie = it.substringBefore(';') }
            return c.inputStream.bufferedReader().readText()
        } finally {
            c.disconnect()
        }
    }
}
