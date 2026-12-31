package br.com.callserver.app

import android.content.pm.ActivityInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toAndroidRect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.round
import androidx.compose.ui.unit.roundToIntRect
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import kotlin.math.max
import kotlin.math.min
import kotlinx.coroutines.delay
import uniffi.call_mobile.VideoKind

/** Um vídeo da chamada: de quem e qual. */
data class Shown(val user: String, val kind: VideoKind)

private const val LARGEST_ZOOM = 6f
private const val TAP_ZOOM = 2.5f
private const val CONTROLS_MS = 3_000L

/** O pedaço da imagem à vista na tela cheia. `offset` é quanto ela anda a partir do centro. */
data class Zoom(val scale: Float = 1f, val offset: Offset = Offset.Zero) {
    /**
     * Aumenta `by` vezes em volta de `at` (a partir do centro) e anda `pan`, sem mostrar além da
     * borda. `picture` é o tamanho da imagem sem zoom, dentro de `room`.
     */
    fun change(by: Float, at: Offset, pan: Offset, picture: Size, room: Size): Zoom {
        val next = (scale * by).coerceIn(1f, LARGEST_ZOOM)
        val moved = (offset - at) * (next / scale) + at + pan
        val x = max(0f, (picture.width * next - room.width) / 2)
        val y = max(0f, (picture.height * next - room.height) / 2)
        return Zoom(next, Offset(moved.x.coerceIn(-x, x), moved.y.coerceIn(-y, y)))
    }
}

/** A imagem, inteira e centralizada no espaço que houver, aumentada por `zoom`. */
@Composable
fun VideoBox(
    store: Store,
    shown: Shown,
    modifier: Modifier = Modifier,
    zoom: Zoom = Zoom(),
    onPicture: (Size) -> Unit = {},
) = key(shown) {
    var size by remember { mutableStateOf<IntSize?>(null) }
    var failed by remember { mutableStateOf(false) }
    BoxWithConstraints(modifier.background(Color.Black).clipToBounds(), Alignment.Center) {
        val room = Size(constraints.maxWidth.toFloat(), constraints.maxHeight.toFloat())
        val picture = fit(size, room)
        LaunchedEffect(picture) { onPicture(picture) }
        if (!failed) {
            val density = LocalDensity.current
            val (width, height) = with(density) {
                (picture.width * zoom.scale).toDp() to (picture.height * zoom.scale).toDp()
            }
            VideoSurface(
                store, shown, { size = it }, { failed = true },
                Modifier.offset { zoom.offset.round() }.requiredSize(width, height),
            )
        }
        val text = when {
            failed -> "Este celular não consegue mostrar esta imagem."
            size == null -> "Abrindo a imagem…"
            else -> null
        }
        if (text != null) {
            OnVideo {
                Text(text, Modifier.padding(16.dp), Colors.muted, textAlign = TextAlign.Center)
            }
        }
    }
}

/** Conta de onde a janela flutuante deve sair, para a animação partir da imagem. */
fun Modifier.floatsFrom(store: Store) = onGloballyPositioned {
    store.place.value = it.boundsInWindow().roundToIntRect().toAndroidRect()
}

/** O maior tamanho de `size` que cabe inteiro em `room`; sem saber dele, o espaço todo. */
fun fit(size: IntSize?, room: Size): Size {
    if (size == null || size.width <= 0 || size.height <= 0) return room
    val scale = min(room.width / size.width, room.height / size.height)
    return Size(size.width * scale, size.height * scale)
}

/** Recebe e decodifica enquanto a superfície existir: fora da tela, nada chega pela rede. */
@Composable
private fun VideoSurface(
    store: Store,
    shown: Shown,
    onSize: (IntSize) -> Unit,
    onFail: () -> Unit,
    modifier: Modifier,
) = AndroidView(
    { context ->
        val view = SurfaceView(context)
        // Assistir não é mexer na tela: sem isto, ela apagaria no meio.
        view.keepScreenOn = true
        view.holder.addCallback(object : SurfaceHolder.Callback {
            private var player: Player? = null

            override fun surfaceCreated(holder: SurfaceHolder) {
                val video = store.app.openVideo(shown.user, shown.kind) ?: return
                player = Player(
                    holder.surface, video,
                    { size -> view.post { onSize(size) } },
                    { view.post(onFail) },
                )
            }

            override fun surfaceChanged(holder: SurfaceHolder, format: Int, w: Int, h: Int) = Unit

            override fun surfaceDestroyed(holder: SurfaceHolder) {
                player?.close()
                player = null
            }
        })
        view
    },
    modifier,
)

/** A câmera deste celular. Sem ela (nos testes), a prévia fica vazia. */
val LocalSelfCamera = staticCompositionLocalOf<SelfCamera?> { null }

/** O que a sua câmera mostra, como num espelho. */
@Composable
fun SelfVideo(camera: SelfCamera, modifier: Modifier = Modifier) = AndroidView(
    { context ->
        val view = SurfaceView(context)
        view.keepScreenOn = true
        view.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) = Unit

            override fun surfaceChanged(holder: SurfaceHolder, format: Int, w: Int, h: Int) {
                val turn = (view.display?.rotation ?: Surface.ROTATION_0) * 90
                camera.show(Mirror(holder.surface, IntSize(w, h), turn))
            }

            override fun surfaceDestroyed(holder: SurfaceHolder) = camera.show(null)
        })
        view
    },
    modifier,
)

/**
 * A imagem na tela inteira, com pinça para aumentar e `buttons` ao lado do título, que somem
 * sozinhos, menos em uso (`busy`). Na janela flutuante, só a imagem.
 */
@Composable
fun FullVideo(
    store: Store,
    shown: Shown,
    title: String,
    floating: Boolean,
    busy: Boolean,
    onClose: () -> Unit,
    buttons: @Composable () -> Unit,
) {
    BackHandler(onBack = onClose)
    var zoom by remember(shown, floating) { mutableStateOf(Zoom()) }
    var picture by remember { mutableStateOf(Size.Zero) }
    var controls by remember { mutableStateOf(true) }
    if (!floating) WholeScreen(wide = picture.width >= picture.height)
    LaunchedEffect(controls, busy) {
        if (controls && !busy) {
            delay(CONTROLS_MS)
            controls = false
        }
    }
    Box(
        Modifier.fillMaxSize().background(Color.Black)
            .pointerInput(shown, floating) {
                val room = Size(size.width.toFloat(), size.height.toFloat())
                val center = Offset(room.width / 2, room.height / 2)
                detectTransformGestures { at, pan, by, _ ->
                    zoom = zoom.change(by, at - center, pan, picture, room)
                }
            }
            .pointerInput(shown, floating) {
                val room = Size(size.width.toFloat(), size.height.toFloat())
                val center = Offset(room.width / 2, room.height / 2)
                detectTapGestures(
                    onDoubleTap = { at ->
                        zoom = if (zoom.scale > 1f) {
                            Zoom()
                        } else {
                            zoom.change(TAP_ZOOM, at - center, Offset.Zero, picture, room)
                        }
                    },
                    onTap = { controls = !controls },
                )
            }
            .semantics {
                contentDescription = title
                onClick("mostrar os botões") {
                    controls = true
                    true
                }
            },
    ) {
        val place = if (floating) Modifier else Modifier.floatsFrom(store)
        VideoBox(store, shown, place.fillMaxSize(), zoom) { picture = it }
        if (controls && !floating) {
            OnVideo {
                Row(
                    Modifier.fillMaxWidth().background(Color.Black.copy(alpha = 0.6f))
                        .windowInsetsPadding(
                            WindowInsets.safeDrawing.only(
                                WindowInsetsSides.Top + WindowInsetsSides.Horizontal,
                            ),
                        ),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    GlyphButton(R.drawable.ic_back, "Sair da tela cheia", onClick = onClose)
                    Box(Modifier.weight(1f)) { Title(title) }
                    buttons()
                }
            }
        }
    }
}

/** Esconde as barras do sistema e, para uma imagem larga, deita a tela. Desfaz ao sair. */
@Composable
private fun WholeScreen(wide: Boolean) {
    val activity = LocalActivity.current ?: return
    DisposableEffect(activity) {
        val bars = WindowCompat.getInsetsController(activity.window, activity.window.decorView)
        bars.systemBarsBehavior =
            WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars.hide(WindowInsetsCompat.Type.systemBars())
        onDispose {
            bars.show(WindowInsetsCompat.Type.systemBars())
            activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
    }
    LaunchedEffect(activity, wide) {
        activity.requestedOrientation = if (wide) {
            ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        } else {
            ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
    }
}

/** A internet de agora é cobrada por uso: dados móveis, ou o Wi-Fi de outro celular. */
@Composable
fun meteredNetwork(): State<Boolean> {
    val manager = LocalContext.current.getSystemService(ConnectivityManager::class.java)
    return produceState(manager.isActiveNetworkMetered, manager) {
        val callback = object : ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(network: Network, now: NetworkCapabilities) {
                value = !now.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
            }
        }
        manager.registerDefaultNetworkCallback(callback)
        awaitDispose { manager.unregisterNetworkCallback(callback) }
    }
}

/** Antes do primeiro vídeo da chamada nos dados móveis. */
@Composable
fun MobileDataDialog(onDismiss: () -> Unit, onAllow: (always: Boolean) -> Unit) = AlertDialog(
    onDismissRequest = onDismiss,
    title = { Text("Ver nos dados móveis?") },
    text = {
        Text(
            "Por hora, uma tela gasta de 3 GB (1080p) a 11 GB (4K), e cada câmera, " +
                "cerca de 1,5 GB.",
        )
    },
    confirmButton = {
        TextButton({ onAllow(false) }) { Text("Ver nesta chamada") }
        TextButton({ onAllow(true) }) { Text("Sempre ver") }
    },
    dismissButton = { TextButton(onDismiss) { Text("Agora não") } },
)
