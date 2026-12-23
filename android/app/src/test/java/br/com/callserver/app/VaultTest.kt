package br.com.callserver.app

import javax.crypto.SecretKey
import javax.crypto.spec.SecretKeySpec
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class VaultTest {
    @get:Rule
    val dir = TemporaryFolder()
    private val file by lazy { dir.root.resolve("sessao") }
    private fun vault(key: Byte = 1): Vault {
        val secret: SecretKey = SecretKeySpec(ByteArray(32) { key }, "AES")
        return Vault(file) { secret }
    }

    @Test
    fun `a sessao volta e nunca fica legivel no arquivo`() {
        assertNull(vault().read())
        vault().write("cookie-1")
        vault().write("cookie-2")
        assertEquals("cookie-2", vault().read())
        assertFalse(file.readBytes().decodeToString().contains("cookie"))
        assertEquals(listOf("sessao"), dir.root.list()!!.toList())
    }

    @Test
    fun `sair da conta apaga o arquivo`() {
        vault().write("cookie")
        vault().write(null)
        assertFalse(file.exists())
        assertNull(vault().read())
    }

    @Test
    fun `com a chave perdida ou o arquivo estragado se entra de novo`() {
        vault().write("cookie")
        assertNull(vault(key = 2).read())
        file.writeBytes(byteArrayOf(1, 2, 3))
        assertNull(vault().read())
    }
}
