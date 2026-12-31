package br.com.callserver.app

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.Color as Argb
import android.net.Uri
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.core.graphics.scale
import java.io.ByteArrayOutputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import uniffi.call_mobile.AppException
import uniffi.call_mobile.Chat
import uniffi.call_mobile.ChatImage
import uniffi.call_mobile.Chosen
import uniffi.call_mobile.Size
import uniffi.call_mobile.imageRules
import uniffi.call_mobile.uploadSize

/** Abre a imagem escolhida e a deixa pronta para subir; `null` se ela não abre. */
suspend fun prepare(resolver: ContentResolver, uri: Uri): Chosen? {
    val opened = openChosen(resolver, uri, Argb.WHITE) { width, height ->
        uploadSize(width.toUInt(), height.toUInt())
    } ?: return null
    return withContext(Dispatchers.Default) {
        val rules = imageRules()
        val quality = rules.quality.toInt()
        var picture = opened
        var jpeg = picture.jpeg(quality)
        // Menor, e não com menos qualidade: texto borrado é pior que texto pequeno.
        while (jpeg.size > rules.maxBytes.toInt()) {
            picture = picture.scale(picture.width * 3 / 4, picture.height * 3 / 4)
            jpeg = picture.jpeg(quality)
        }
        val small = shrink(picture.width, picture.height, rules.thumbSide.toInt())
        val thumb = picture.scale(small.width.toInt(), small.height.toInt()).jpeg(quality)
        Chosen(jpeg, thumb, Size(picture.width.toUInt(), picture.height.toUInt()))
    }
}

/** Só os pixels: a localização e o resto do que a câmera anotou ficam no celular. */
private fun Bitmap.jpeg(quality: Int): ByteArray {
    // As fotos HDR levariam uma segunda imagem dentro do arquivo, e o servidor recusa o que sobra.
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) gainmap = null
    return ByteArrayOutputStream().also { compress(Bitmap.CompressFormat.JPEG, quality, it) }
        .toByteArray()
}

/** Quantas ainda cabem na próxima mensagem, contando as que estão abrindo. */
private fun Store.room(chat: Chat) =
    (chat.room.toInt() - (opening.value[chat.channel] ?: 0)).coerceAtLeast(0)

/** Abre as imagens escolhidas, uma de cada vez, e as põe na próxima mensagem, até caberem 4. */
fun Store.attach(resolver: ContentResolver, chat: Chat, chosen: List<Uri>) {
    val channel = chat.channel
    val uris = chosen.take(room(chat))
    if (uris.size < chosen.size) notice(FULL)
    fun open(more: Int) = opening.update { it + (channel to (it[channel] ?: 0) + more) }
    open(uris.size)
    act {
        for (uri in uris) {
            try {
                val image = prepare(resolver, uri)
                if (image == null) notice("Não consegui abrir essa imagem.") else attach(channel, image)
            } catch (refused: AppException) {
                notice(refused.text())
            } finally {
                open(-1)
            }
        }
    }
}

private val FULL get() = "Cada mensagem leva até ${imageRules().maxImages} imagens."

@Composable
fun AttachButton(store: Store, chat: Chat, modifier: Modifier = Modifier) {
    // O do app, e não o da tela: ela pode fechar enquanto as imagens abrem.
    val resolver = LocalContext.current.applicationContext.contentResolver
    val most = remember { imageRules().maxImages.toInt() }
    val picker = rememberLauncherForActivityResult(PickMultipleVisualMedia(most)) {
        store.attach(resolver, chat, it)
    }
    GlyphButton(R.drawable.ic_image, "Enviar imagens", modifier) {
        val room = store.room(chat)
        if (room == 0) {
            store.notice(FULL)
        } else {
            // Elas vão na ordem dos toques. O seletor não aceita um limite menor que 2.
            val limit = maxOf(room, 2)
            picker.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly, limit, true))
        }
    }
}

/** As imagens que vão na próxima mensagem, e as que ainda estão abrindo. */
@Composable
fun Tray(images: List<ChatImage>, opening: Int, onRemove: (id: String) -> Unit) {
    if (images.isEmpty() && opening == 0) return
    Row(
        Modifier.horizontalScroll(rememberScrollState()).padding(start = 12.dp, top = 8.dp),
        Arrangement.spacedBy(4.dp),
    ) {
        images.forEachIndexed { index, image ->
            val which = if (images.size == 1) "a imagem" else "a imagem ${index + 1}"
            Box(Modifier.size(84.dp)) {
                Thumb(image.id, Modifier.align(Alignment.BottomStart).size(76.dp))
                Box(
                    Modifier.align(Alignment.TopEnd).size(48.dp)
                        .clickable(role = Role.Button) { onRemove(image.id) }
                        .semantics { contentDescription = "Tirar $which" },
                    Alignment.TopEnd,
                ) {
                    Box(
                        Modifier.size(24.dp).background(Colors.text, CircleShape),
                        Alignment.Center,
                    ) {
                        Icon(
                            painterResource(R.drawable.ic_close), null, Modifier.size(16.dp),
                            Colors.background,
                        )
                    }
                }
            }
        }
        repeat(opening) {
            Box(Modifier.size(84.dp)) {
                Box(
                    Modifier.align(Alignment.BottomStart).size(76.dp)
                        .background(Colors.raised, CORNER)
                        .semantics { contentDescription = "Abrindo uma imagem" },
                    Alignment.Center,
                ) { CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 2.dp) }
            }
        }
    }
}
