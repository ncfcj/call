//! As funções que o Kotlin chama (`Nativo.kt`). Uma chamada por vez. As que esperam a rede
//! bloqueiam: o Kotlin as chama fora da thread da tela.

use std::{
    sync::{Arc, Mutex, OnceLock, atomic::Ordering::Relaxed},
    time::Duration,
};

use jni::{
    JNIEnv,
    objects::{JClass, JLongArray, JString},
    sys::{jboolean, jbyteArray, jint, jstring},
};

use crate::{
    audio::{Audio, Eco},
    sala::{Chamada, trava},
};

struct Aberta {
    chamada: Arc<Chamada>,
    audio: Audio,
}

static ABERTA: Mutex<Option<Aberta>> = Mutex::new(None);

fn motor() -> &'static tokio::runtime::Runtime {
    static MOTOR: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    MOTOR.get_or_init(|| {
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                .with_tag("CallNativo"),
        );
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("o tokio devia subir")
    })
}

fn chamada() -> Option<Arc<Chamada>> {
    trava(&ABERTA).as_ref().map(|a| a.chamada.clone())
}

fn texto(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

fn devolver(env: &JNIEnv, s: &str) -> jstring {
    env.new_string(s).map_or(std::ptr::null_mut(), jni::objects::JString::into_raw)
}

/// Entra na sala, ou entra de novo por outra rede. Devolve vazio, ou o erro.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_br_com_callserver_prototipo_Nativo_entrar(
    mut env: JNIEnv,
    _: JClass,
    url: JString,
    token: JString,
    eco: jint,
) -> jstring {
    let (url, token) = (texto(&mut env, &url), texto(&mut env, &token));
    let motor = motor();
    let c = {
        let mut aberta = trava(&ABERTA);
        aberta
            .get_or_insert_with(|| {
                let chamada = Arc::new(Chamada::nova());
                let audio = Audio::abrir(chamada.dividido.clone(), Eco::from(eco));
                Aberta { chamada, audio }
            })
            .chamada
            .clone()
    };
    let erro = motor.block_on(c.entrar(url, token)).err().unwrap_or_default();
    devolver(&env, &erro)
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_br_com_callserver_prototipo_Nativo_sair(_: JNIEnv, _: JClass) {
    let aberta = trava(&ABERTA).take();
    if let Some(a) = aberta {
        drop(a.audio);
        motor().block_on(a.chamada.sair());
    }
}

/// Troca quem tira o eco: reabre o microfone e a saída.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_br_com_callserver_prototipo_Nativo_eco(
    _: JNIEnv,
    _: JClass,
    eco: jint,
) {
    if let Some(a) = trava(&ABERTA).as_mut() {
        // Fecha primeiro: os dois não dividem o microfone.
        a.audio.fechar();
        a.audio = Audio::abrir(a.chamada.dividido.clone(), Eco::from(eco));
    }
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_br_com_callserver_prototipo_Nativo_mudo(
    _: JNIEnv,
    _: JClass,
    mudo: jboolean,
) {
    if let Some(c) = chamada() {
        c.dividido.mudo.store(mudo != 0, Relaxed);
    }
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_br_com_callserver_prototipo_Nativo_assistir(
    _: JNIEnv,
    _: JClass,
    quer: jboolean,
) {
    if let Some(c) = chamada() {
        motor().block_on(c.assistir(quer != 0));
    }
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_br_com_callserver_prototipo_Nativo_numeros(
    env: JNIEnv,
    _: JClass,
) -> jstring {
    let t = trava(&ABERTA).as_ref().map_or_else(String::new, |a| {
        format!(
            "{}audio={}\nsessao_do_audio={}\n",
            a.chamada.dividido.numeros(),
            trava(&a.audio.descricao).replace('\n', " "),
            a.audio.sessao.load(Relaxed),
        )
    });
    devolver(&env, &t)
}

/// O próximo quadro H.264 da tela (nulo se não veio em `espera_ms`); o tempo dele vai em `tempo[0]`.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_br_com_callserver_prototipo_Nativo_quadro(
    env: JNIEnv,
    _: JClass,
    tempo: JLongArray,
    espera_ms: jint,
) -> jbyteArray {
    let espera = Duration::from_millis(u64::try_from(espera_ms).unwrap_or(0));
    let quadro = chamada().and_then(|c| c.dividido.proximo_quadro(espera));
    let Some(quadro) = quadro else { return std::ptr::null_mut() };
    let t = i64::try_from(quadro.tempo).unwrap_or(i64::MAX);
    if env.set_long_array_region(&tempo, 0, &[t]).is_err() {
        return std::ptr::null_mut();
    }
    env.byte_array_from_slice(&quadro.dados)
        .map_or(std::ptr::null_mut(), jni::objects::JByteArray::into_raw)
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_br_com_callserver_prototipo_Nativo_pedirQuadroChave(
    _: JNIEnv,
    _: JClass,
) {
    if let Some(c) = chamada() {
        c.dividido.pedir_quadro_chave();
    }
}
