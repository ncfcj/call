//! Duas chamadas do protótipo num Nexus de verdade, em 127.0.0.1.

use std::{
    sync::atomic::Ordering::Relaxed,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use nexus_proto::token::{Permissao, assinar};
use prototipo_nativo::{
    sala::Chamada,
    voz::{Codificador, FRAME},
};

const SEGREDO: &[u8] = b"segredo-de-teste-com-mais-de-32-caracteres";

async fn servidor() -> nexus_sfu::Servidor {
    nexus_sfu::iniciar(nexus_sfu::Configuracao {
        http: "127.0.0.1:0".parse().unwrap(),
        udp: "127.0.0.1:0".parse().unwrap(),
        udp_anunciado: None,
        stun: None,
        ips_locais: Vec::new(),
        segredo: SEGREDO.to_vec(),
        url_dos_avisos: None,
    })
    .await
    .expect("o servidor devia subir")
}

fn token(nome: &str) -> String {
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let p = Permissao {
        identidade: nome.into(),
        nome: nome.into(),
        sala: "sala".into(),
        publicar: true,
        expira: agora + 600,
    };
    assinar(&p, SEGREDO)
}

async fn esperar(c: &Chamada, trecho: &str) {
    for _ in 0..100 {
        if c.dividido.numeros().contains(trecho) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("não chegou a {trecho:?}:\n{}", c.dividido.numeros());
}

/// Fala um tom por `quadros` quadros de 20 ms e devolve o nível do que o outro tocou.
async fn falar(de: &Chamada, para: &Chamada, quadros: usize) -> f32 {
    let mut codificador = Codificador::default();
    let mut relogio = tokio::time::interval(Duration::from_millis(20));
    let mut ouvido = Vec::new();
    for q in 0..quadros {
        relogio.tick().await;
        let tom: Vec<f32> = (0..FRAME)
            .map(|i| {
                ((q * FRAME + i) as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() / 2.0
            })
            .collect();
        de.dividido.falar(codificador.codificar(&tom).unwrap());
        let mut saida = [0.0; FRAME];
        para.dividido.mistura.lock().unwrap().encher(&mut saida);
        ouvido.extend(saida);
    }
    let fim = &ouvido[ouvido.len() / 2..];
    (fim.iter().map(|s| s * s).sum::<f32>() / fim.len() as f32).sqrt()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_voz_passa_e_continua_depois_de_trocar_de_conexao() {
    let s = servidor().await;
    let url = format!("ws://{}/rtc", s.http);
    let (ana, beto) = (Chamada::nova(), Chamada::nova());
    ana.entrar(url.clone(), token("ana")).await.unwrap();
    beto.entrar(url.clone(), token("beto")).await.unwrap();
    esperar(&ana, "estado=na sala").await;
    esperar(&beto, "estado=na sala").await;

    // Um tom de amplitude 0,5 tem RMS de 0,35.
    let nivel = falar(&ana, &beto, 100).await;
    assert!((0.3..0.4).contains(&nivel), "nível {nivel}");

    // A rede da Ana mudou: ela entra de novo. O servidor tira a conexão antiga, e isso não pode
    // aparecer como "removido".
    ana.entrar(url, token("ana")).await.unwrap();
    esperar(&ana, "estado=na sala").await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(ana.dividido.numeros().contains("estado=na sala"), "{}", ana.dividido.numeros());
    let nivel = falar(&ana, &beto, 100).await;
    assert!((0.3..0.4).contains(&nivel), "depois da troca, nível {nivel}");
    let nivel = falar(&beto, &ana, 100).await;
    assert!((0.3..0.4).contains(&nivel), "a volta, nível {nivel}");
    assert_eq!(beto.dividido.numeros.quadros.load(Relaxed), 0);
    ana.sair().await;
    esperar(&beto, "pessoas=\n").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn entrar_por_outro_aparelho_aparece_como_removido() {
    let s = servidor().await;
    let url = format!("ws://{}/rtc", s.http);
    let (celular, pc) = (Chamada::nova(), Chamada::nova());
    celular.entrar(url.clone(), token("ana")).await.unwrap();
    esperar(&celular, "estado=na sala").await;
    pc.entrar(url, token("ana")).await.unwrap();
    esperar(&celular, "estado=removido").await;
    esperar(&pc, "estado=na sala").await;
}

#[tokio::test]
async fn sem_servidor_o_estado_e_caiu() {
    let c = Chamada::nova();
    assert!(c.entrar("ws://127.0.0.1:1/rtc".into(), token("ana")).await.is_err());
    esperar(&c, "estado=caiu").await;
}
