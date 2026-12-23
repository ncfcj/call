package br.com.callserver.app

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Onde a sessão fica no celular: um arquivo cifrado com uma chave que o Android Keystore não deixa
 * sair do aparelho. Ele troca a cada renovação, então a gravação nunca pode ficar pela metade.
 */
class Vault(private val file: File, private val key: () -> SecretKey = ::keystoreKey) {
    /** `null` também se a chave se perdeu ou o arquivo estragou: a pessoa entra de novo. */
    fun read(): String? = runCatching {
        val bytes = file.readBytes()
        val cipher = Cipher.getInstance(AES)
        cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_BITS, bytes, 0, IV_LEN))
        cipher.doFinal(bytes, IV_LEN, bytes.size - IV_LEN).decodeToString()
    }.getOrNull()

    @Synchronized
    fun write(secret: String?) {
        if (secret == null) {
            file.delete()
            return
        }
        val cipher = Cipher.getInstance(AES)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val new = File(file.path + ".novo")
        new.outputStream().use {
            it.write(cipher.iv + cipher.doFinal(secret.encodeToByteArray()))
            it.fd.sync()
        }
        new.renameTo(file)
    }

    private companion object {
        const val AES = "AES/GCM/NoPadding"
        const val IV_LEN = 12
        const val TAG_BITS = 128
    }
}

private const val KEYSTORE = "AndroidKeyStore"
private const val ALIAS = "sessao"

private fun keystoreKey(): SecretKey {
    val store = KeyStore.getInstance(KEYSTORE).apply { load(null) }
    (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
    val spec = KeyGenParameterSpec.Builder(
        ALIAS,
        KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
    )
        .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
        .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
        .build()
    val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE)
    return generator.apply { init(spec) }.generateKey()
}
