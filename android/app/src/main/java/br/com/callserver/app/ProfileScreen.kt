package br.com.callserver.app

import android.graphics.Bitmap
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.call_mobile.AppException
import uniffi.call_mobile.Framing
import uniffi.call_mobile.Home
import uniffi.call_mobile.PictureKind
import uniffi.call_mobile.Profile
import uniffi.call_mobile.ProfileTexts
import uniffi.call_mobile.checkTexts

/** O que está nas caixas, ainda não salvo. */
private data class Typed(val about: String, val games: String, val steam: String) {
    constructor(texts: ProfileTexts) :
        this(texts.about, texts.games.joinToString(", "), texts.steam)

    companion object {
        val Saver = listSaver<Typed?, String>(
            { it?.run { listOf(about, games, steam) }.orEmpty() },
            { if (it.isEmpty()) null else Typed(it[0], it[1], it[2]) },
        )
    }
}

/** O seu perfil, para mudar. */
@Composable
fun ProfileScreen(store: Store, nav: Nav, home: Home) {
    var kind by rememberSaveable { mutableStateOf(PictureKind.PHOTO) }
    var chosen by rememberSaveable { mutableStateOf<String?>(null) }
    var typed by rememberSaveable(stateSaver = Typed.Saver) { mutableStateOf<Typed?>(null) }
    var saved by remember { mutableStateOf<Profile?>(null) }
    var failed by remember { mutableStateOf<String?>(null) }
    var round by remember { mutableIntStateOf(0) }
    LaunchedEffect(round) {
        failed = null
        try {
            val profile = store.app.profile(home.me.id)
            saved = profile
            // O que já estava digitado antes de girar a tela continua.
            if (typed == null) typed = Typed(profile.texts)
        } catch (refused: AppException) {
            failed = refused.text()
        }
    }
    val picker = rememberLauncherForActivityResult(PickVisualMedia()) { chosen = it?.toString() }
    chosen?.let { uri ->
        FramingScreen(store, home.me.id, kind, uri.toUri(), { chosen = null }) { id ->
            if (kind == PictureKind.BANNER) saved = saved?.copy(banner = id)
            chosen = null
        }
        return
    }

    val asking = rememberAsking()
    val now = saved
    val boxes = typed
    val checked = remember(boxes) { boxes?.run { checkTexts(about, games, steam) } }
    val changed = now != null && boxes != null && checked?.texts != now.texts
    var leaving by remember { mutableStateOf(false) }
    fun leave() {
        // O que cada tela guarda sobrevive a ela: sem isto, o texto velho voltaria na próxima vez.
        typed = null
        nav.back()
    }
    fun back() = if (changed) leaving = true else leave()
    BackHandler(onBack = ::back)
    Screen({ Title("Seu perfil") }, onBack = ::back) { padding ->
        if (now == null || boxes == null || checked == null) {
            Centered {
                failed?.let {
                    Empty("Não consegui abrir o perfil", it) { FillButton("Tentar de novo") { round += 1 } }
                } ?: CircularProgressIndicator()
            }
            return@Screen
        }
        Column(
            Modifier.fillMaxSize().padding(padding).imePadding()
                .verticalScroll(rememberScrollState()).padding(16.dp),
            Arrangement.spacedBy(12.dp),
        ) {
            fun choose(what: PictureKind) {
                kind = what
                picker.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly))
            }
            fun remove(what: PictureKind, said: String) = asking.ask(store) {
                removePicture(what)
                if (what == PictureKind.BANNER) saved = saved?.copy(banner = null)
                store.notice(said)
            }
            Banner(home.me.id, now.banner)
            PictureButtons(
                "banner", now.banner != null, !asking.busy, { choose(PictureKind.BANNER) },
            ) { remove(PictureKind.BANNER, "Banner removido.") }
            Row(
                horizontalArrangement = Arrangement.spacedBy(16.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Avatar(home.me, 96.dp, marked = false)
                Column {
                    Text(home.me.name, style = MaterialTheme.typography.titleLarge)
                    Text("@${home.me.username}", color = Colors.muted)
                }
            }
            PictureButtons(
                "foto", home.me.photo != null, !asking.busy, { choose(PictureKind.PHOTO) },
            ) { remove(PictureKind.PHOTO, "Foto removida.") }

            val count = boxes.about.trim().let { it.codePointCount(0, it.length) }
            Box(
                "Sobre você", boxes.about, { typed = boxes.copy(about = it) }, !asking.busy,
                "$count/250", checked.about, lines = 3,
            )
            Box(
                "Jogos favoritos", boxes.games, { typed = boxes.copy(games = it) }, !asking.busy,
                "Até 6, separados por vírgulas", checked.games,
            )
            Box(
                "Nome na Steam", boxes.steam, { typed = boxes.copy(steam = it) }, !asking.busy,
                "O nome que os outros procuram para achar você lá", checked.steam,
            )
            ErrorText(asking.error)
            SubmitButton("Salvar", asking, changed && checked.texts != null) {
                asking.ask(store) {
                    val profile = saveProfile(checkNotNull(checked.texts))
                    saved = profile
                    typed = Typed(profile.texts)
                    store.notice("Perfil salvo.")
                }
            }
            Text(
                "O perfil aparece para os seus amigos, para quem está num grupo ou já conversou " +
                    "com você e para quem recebe um pedido de amizade seu.",
                color = Colors.muted,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
    if (leaving) {
        Confirm(
            "Sair sem salvar?", "O que você escreveu se perde.", "Sair sem salvar",
            { leaving = false }, ::leave,
        )
    }
}

@Composable
private fun PictureButtons(
    what: String,
    has: Boolean,
    enabled: Boolean,
    onChoose: () -> Unit,
    onRemove: () -> Unit,
) = Row {
    TextButton(onChoose, enabled = enabled) { Text(if (has) "Trocar $what" else "Escolher $what") }
    if (has) {
        TextButton(
            onRemove, Modifier.semantics { contentDescription = "Remover $what" }, enabled,
        ) { Text("Remover") }
    }
}

/** Uma caixa de texto com uma dica embaixo, que dá lugar ao que está errado. */
@Composable
private fun Box(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    enabled: Boolean,
    hint: String,
    wrong: String?,
    lines: Int = 1,
) = OutlinedTextField(
    value,
    onChange,
    Modifier.fillMaxWidth(),
    enabled,
    label = { Text(label) },
    supportingText = { Text(wrong?.replaceFirstChar(Char::uppercase) ?: hint) },
    isError = wrong != null,
    singleLine = lines == 1,
    minLines = lines,
    keyboardOptions = KeyboardOptions(
        capitalization = KeyboardCapitalization.Sentences,
        imeAction = if (lines == 1) ImeAction.Done else ImeAction.Default,
    ),
)

/** O maior lado da imagem escolhida enquanto a pessoa a recorta. */
private const val WORKING_SIDE = 2_048

/** Posicionar a imagem escolhida: arrastar, e aproximar com dois dedos ou com a barra. */
@Composable
private fun FramingScreen(
    store: Store,
    me: String,
    kind: PictureKind,
    uri: Uri,
    onCancel: () -> Unit,
    onDone: (id: String?) -> Unit,
) {
    val photo = kind == PictureKind.PHOTO
    val resolver = LocalContext.current.contentResolver
    val behind = Colors.person(me).toArgb()
    val asking = rememberAsking()
    var picture by remember { mutableStateOf<Bitmap?>(null) }
    LaunchedEffect(uri) {
        val opened = openChosen(resolver, uri, behind) { w, h -> shrink(w, h, WORKING_SIDE) }
        if (opened == null) {
            store.notice("Não consegui abrir essa imagem.")
            onCancel()
        }
        picture = opened
    }
    // Enviando, já não dá para voltar atrás.
    fun cancel() {
        if (!asking.busy) onCancel()
    }
    BackHandler(onBack = ::cancel)
    Screen({ Title(if (photo) "Ajustar a foto" else "Ajustar o banner") }, ::cancel) { padding ->
        val bitmap = picture
        if (bitmap == null) {
            Centered { CircularProgressIndicator() }
            return@Screen
        }
        val framing = remember(bitmap) {
            Framing(kind, bitmap.width.toUInt(), bitmap.height.toUInt())
        }
        var framed by remember(framing) { mutableStateOf(framing.framed()) }
        val image = remember(bitmap) { bitmap.asImageBitmap() }
        Column(
            Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState())
                .padding(16.dp),
            Arrangement.spacedBy(16.dp),
            Alignment.CenterHorizontally,
        ) {
            Text(
                "Arraste para posicionar e use dois dedos para aproximar.",
                color = Colors.muted,
            )
            Canvas(
                Modifier.widthIn(max = if (photo) 320.dp else 640.dp).fillMaxWidth()
                    .aspectRatio(if (photo) 1f else 3f).clip(BIG_CORNER)
                    .semantics { contentDescription = "Como a imagem vai ficar" }
                    .pointerInput(framing, asking.busy) {
                        if (asking.busy) return@pointerInput
                        detectTransformGestures { _, pan, zoom, _ ->
                            framed = framing.drag(pan.x, pan.y, size.width.toFloat(), zoom)
                        }
                    },
            ) {
                drawImage(
                    image,
                    IntOffset(framed.x.toInt(), framed.y.toInt()),
                    IntSize(framed.width.toInt(), framed.height.toInt()),
                    dstSize = IntSize(size.width.roundToInt(), size.height.roundToInt()),
                    filterQuality = FilterQuality.Medium,
                )
            }
            Slider(
                framed.zoom,
                { framed = framing.zoomTo(it) },
                Modifier.widthIn(max = 640.dp).semantics { contentDescription = "Aproximar" },
                !asking.busy,
                1f..framing.zoomMax(),
            )
            ErrorText(asking.error)
            SubmitButton(if (photo) "Usar esta foto" else "Usar este banner", asking, true) {
                val piece = framed
                asking.ask(store) {
                    val rgb = withContext(Dispatchers.Default) { bitmap.cut(piece, framing.output()) }
                    val id = setPicture(kind, rgb)
                    store.notice(if (photo) "Foto trocada." else "Banner trocado.")
                    onDone(id)
                }
            }
        }
    }
}
