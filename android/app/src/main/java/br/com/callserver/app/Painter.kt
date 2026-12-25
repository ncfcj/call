package br.com.callserver.app

import android.graphics.SurfaceTexture
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLContext
import android.opengl.EGLDisplay
import android.opengl.EGLExt
import android.opengl.EGLSurface
import android.opengl.GLES11Ext
import android.opengl.GLES20
import android.view.Surface
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.IntSize
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Desenha a imagem da câmera, já em pé, na prévia e na entrada do codificador, sem que ela saia da
 * placa de vídeo. Tudo na mesma thread.
 */
class Painter {
    private val display: EGLDisplay = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY)
    private val config: EGLConfig
    private val context: EGLContext

    /** Para ter onde desenhar enquanto não há prévia nem codificador. */
    private val nowhere: EGLSurface
    private val program: Int
    private val corners = ByteBuffer.allocateDirect(CORNERS.size * Float.SIZE_BYTES)
        .order(ByteOrder.nativeOrder()).asFloatBuffer().put(CORNERS).apply { rewind() }

    init {
        val version = IntArray(2)
        check(EGL14.eglInitialize(display, version, 0, version, 1)) { "sem EGL" }
        val found = arrayOfNulls<EGLConfig>(1)
        EGL14.eglChooseConfig(display, CONFIG, 0, found, 0, 1, IntArray(1), 0)
        config = checkNotNull(found[0]) { "sem configuração de EGL" }
        context = EGL14.eglCreateContext(
            display, config, EGL14.EGL_NO_CONTEXT,
            intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, 2, EGL14.EGL_NONE), 0,
        )
        nowhere = EGL14.eglCreatePbufferSurface(
            display, config,
            intArrayOf(EGL14.EGL_WIDTH, 1, EGL14.EGL_HEIGHT, 1, EGL14.EGL_NONE), 0,
        )
        current(nowhere)
        program = program()
    }

    /** Onde a câmera escreve. */
    fun texture(): Int {
        val name = IntArray(1)
        GLES20.glGenTextures(1, name, 0)
        GLES20.glBindTexture(OES, name[0])
        GLES20.glTexParameteri(OES, GLES20.GL_TEXTURE_MIN_FILTER, GLES20.GL_LINEAR)
        GLES20.glTexParameteri(OES, GLES20.GL_TEXTURE_MAG_FILTER, GLES20.GL_LINEAR)
        GLES20.glTexParameteri(OES, GLES20.GL_TEXTURE_WRAP_S, GLES20.GL_CLAMP_TO_EDGE)
        GLES20.glTexParameteri(OES, GLES20.GL_TEXTURE_WRAP_T, GLES20.GL_CLAMP_TO_EDGE)
        return name[0]
    }

    fun forget(texture: Int) = GLES20.glDeleteTextures(1, intArrayOf(texture), 0)

    /** Uma superfície para desenhar, do tamanho `size`. */
    inner class Target(surface: Surface, private val size: IntSize) {
        private val egl = EGL14.eglCreateWindowSurface(
            display, config, surface, intArrayOf(EGL14.EGL_NONE), 0,
        )

        init {
            check(egl != EGL14.EGL_NO_SURFACE) { "a superfície não serve" }
        }

        /**
         * Desenha `picture` inteira e centralizada. `timeNs`, para o codificador, é a hora do
         * quadro.
         */
        fun draw(texture: Int, matrix: FloatArray, picture: Upright, timeNs: Long? = null) {
            current(egl)
            // A prévia não espera a tela: seguraria o próximo quadro da câmera.
            EGL14.eglSwapInterval(display, 0)
            GLES20.glClearColor(0f, 0f, 0f, 1f)
            GLES20.glClear(GLES20.GL_COLOR_BUFFER_BIT)
            val room = Size(size.width.toFloat(), size.height.toFloat())
            val (width, height) = fit(picture.size, room).let {
                it.width.roundToInt() to it.height.roundToInt()
            }
            GLES20.glViewport((size.width - width) / 2, (size.height - height) / 2, width, height)
            GLES20.glUseProgram(program)
            GLES20.glBindTexture(OES, texture)
            GLES20.glUniformMatrix4fv(uniform("fromCamera"), 1, false, matrix, 0)
            val angle = Math.toRadians(picture.turn.toDouble())
            GLES20.glUniform2f(uniform("turn"), cos(angle).toFloat(), sin(angle).toFloat())
            GLES20.glUniform1f(uniform("side"), if (picture.flipped) -1f else 1f)
            val corner = GLES20.glGetAttribLocation(program, "corner")
            GLES20.glEnableVertexAttribArray(corner)
            GLES20.glVertexAttribPointer(corner, 2, GLES20.GL_FLOAT, false, 0, corners)
            GLES20.glDrawArrays(GLES20.GL_TRIANGLE_STRIP, 0, 4)
            if (timeNs != null) EGLExt.eglPresentationTimeANDROID(display, egl, timeNs)
            check(EGL14.eglSwapBuffers(display, egl)) { "a superfície acabou" }
        }

        fun release() {
            current(nowhere)
            EGL14.eglDestroySurface(display, egl)
        }
    }

    fun release() {
        EGL14.eglMakeCurrent(
            display, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT,
        )
        EGL14.eglDestroySurface(display, nowhere)
        EGL14.eglDestroyContext(display, context)
        EGL14.eglReleaseThread()
    }

    /** Traz para `texture` o quadro mais novo. */
    fun latest(camera: SurfaceTexture, matrix: FloatArray) {
        current(nowhere)
        camera.updateTexImage()
        camera.getTransformMatrix(matrix)
    }

    private fun current(surface: EGLSurface) =
        check(EGL14.eglMakeCurrent(display, surface, surface, context)) { "o EGL recusou" }

    private fun uniform(name: String) = GLES20.glGetUniformLocation(program, name)

    private fun program(): Int {
        val program = GLES20.glCreateProgram()
        for ((kind, text) in listOf(
            GLES20.GL_VERTEX_SHADER to VERTEX, GLES20.GL_FRAGMENT_SHADER to FRAGMENT,
        )) {
            val shader = GLES20.glCreateShader(kind)
            GLES20.glShaderSource(shader, text)
            GLES20.glCompileShader(shader)
            GLES20.glAttachShader(program, shader)
        }
        GLES20.glLinkProgram(program)
        val linked = IntArray(1)
        GLES20.glGetProgramiv(program, GLES20.GL_LINK_STATUS, linked, 0)
        check(linked[0] != 0) { GLES20.glGetProgramInfoLog(program) }
        return program
    }

    private companion object {
        const val OES = GLES11Ext.GL_TEXTURE_EXTERNAL_OES

        /** `EGL_RECORDABLE_ANDROID`: a superfície serve a um codificador. */
        const val RECORDABLE = 0x3142
        val CONFIG = intArrayOf(
            EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8,
            EGL14.EGL_RENDERABLE_TYPE, EGL14.EGL_OPENGL_ES2_BIT,
            EGL14.EGL_SURFACE_TYPE, EGL14.EGL_WINDOW_BIT or EGL14.EGL_PBUFFER_BIT,
            RECORDABLE, 1, EGL14.EGL_NONE,
        )
        val CORNERS = floatArrayOf(-1f, -1f, 1f, -1f, -1f, 1f, 1f, 1f)

        // Cada canto da saída procura o seu ponto na imagem da câmera: desvira, gira ao contrário e
        // passa pela matriz do Android, que já conta com a posição do sensor no aparelho.
        const val VERTEX = """
            attribute vec2 corner;
            uniform mat4 fromCamera;
            uniform vec2 turn;
            uniform float side;
            varying vec2 at;
            void main() {
                vec2 p = vec2(corner.x * side, corner.y);
                vec2 q = vec2(p.x * turn.x + p.y * turn.y, p.y * turn.x - p.x * turn.y);
                at = (fromCamera * vec4(q * 0.5 + 0.5, 0.0, 1.0)).xy;
                gl_Position = vec4(corner, 0.0, 1.0);
            }
        """
        const val FRAGMENT = """
            #extension GL_OES_EGL_image_external : require
            precision mediump float;
            uniform samplerExternalOES camera;
            varying vec2 at;
            void main() { gl_FragColor = texture2D(camera, at); }
        """
    }
}

/**
 * Como pôr a imagem em pé. `turn` são os graus que o aparelho está virado para a esquerda, e
 * `size`, o tamanho dela já em pé.
 */
data class Upright(val size: IntSize, val turn: Int, val flipped: Boolean)

/** `natural` é o tamanho com o aparelho na posição normal dele. */
fun upright(natural: IntSize, turn: Int, flipped: Boolean) = Upright(
    if (turn % 180 == 0) natural else IntSize(natural.height, natural.width), turn, flipped,
)

/**
 * Para que lado o aparelho está virado, em quartos de volta para a esquerda, do ângulo que o sensor
 * dá (para a direita). Só troca bem depois da metade do caminho, para não ficar indo e voltando.
 */
fun quarterTurn(sensor: Int, before: Int): Int {
    if (sensor < 0) return before // Deitado na mesa: não dá para saber.
    val left = (360 - sensor) % 360
    val away = Math.floorMod(left - before + 180, 360) - 180
    return if (away in -60..60) before else (left + 45) / 90 % 4 * 90
}
