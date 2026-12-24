package br.com.callserver.app

import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val bars = SystemBarStyle.dark(Color.TRANSPARENT)
        enableEdgeToEdge(bars, bars)
        val call = application as CallApplication
        // Só o toque novo no aviso: girar a tela recria a activity com o mesmo pedido.
        if (savedInstanceState == null) follow(intent)
        setContent { CallUi(call.store, call.line) }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        follow(intent)
    }

    /** O que a pessoa tocou no aviso da chamada. */
    private fun follow(intent: Intent) {
        val ask = CallAsk.entries.find { it.name == intent.action } ?: return
        (application as CallApplication).store.asked.value = ask
    }
}
