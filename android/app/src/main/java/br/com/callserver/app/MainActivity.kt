package br.com.callserver.app

import android.app.PictureInPictureParams
import android.content.Intent
import android.content.pm.PackageManager.FEATURE_PICTURE_IN_PICTURE
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.util.Rational
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.CompositionLocalProvider
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    private val store get() = (application as CallApplication).store

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val bars = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        val call = application as CallApplication
        // Só o toque novo no aviso: girar a tela recria a activity com o mesmo pedido.
        if (savedInstanceState == null) follow(intent)
        setContent {
            CompositionLocalProvider(LocalSelfCamera provides call.camera) {
                CallUi(call.store, call.line)
            }
        }
        lifecycleScope.launch {
            combine(call.store.looking, call.store.place, ::Pair)
                .collect { (looking, place) -> offerFloating(looking, place) }
        }
    }

    /** Assistindo, sair do app encolhe a imagem numa janela por cima dos outros. */
    private fun offerFloating(looking: Boolean, place: Rect?) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || !canFloat()) return
        setPictureInPictureParams(
            floatingParams().setAutoEnterEnabled(looking).setSourceRectHint(place).build(),
        )
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        // Do Android 12 em diante, o próprio sistema encolhe.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S || !canFloat()) return
        if (store.looking.value) enterPictureInPictureMode(floatingParams().build())
    }

    override fun onPictureInPictureModeChanged(floating: Boolean, config: Configuration) {
        super.onPictureInPictureModeChanged(floating, config)
        store.floating.value = floating
    }

    private fun canFloat() = packageManager.hasSystemFeature(FEATURE_PICTURE_IN_PICTURE)

    private fun floatingParams() =
        PictureInPictureParams.Builder().setAspectRatio(Rational(16, 9))

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        follow(intent)
    }

    /** O que a pessoa tocou no aviso da chamada. */
    private fun follow(intent: Intent) {
        val ask = CallAsk.entries.find { it.name == intent.action } ?: return
        store.asked.value = ask
    }
}
