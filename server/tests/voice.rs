//! Testes de integração da voz pelo Nexus: o token, os avisos, a sinalização repassada e os
//! pedidos ao Nexus (tirar da sala e conferir a lista).

mod common;

use axum::{Router, http::StatusCode};
use common::{NEXUS_SEGREDO, NEXUS_URL, app, call, invite_path, notice, register, send_notice};
use serde_json::{Value, json};
use sqlx::PgPool;

struct User {
    token: String,
    id: String,
}

async fn user(app: &Router, name: &str) -> User {
    let r = register(app, name).await;
    User {
        token: r.body["access_token"].as_str().unwrap().to_owned(),
        id: r.body["user"]["id"].as_str().unwrap().to_owned(),
    }
}

/// Servidor da ana, com os canais padrão. Devolve (texto, voz).
async fn guild(app: &Router, ana: &User) -> (Value, String, String) {
    let guild =
        call(app, "POST", "/guilds", Some(json!({"name": "Amigos"})), Some(&ana.token), None)
            .await
            .body;
    let uri = format!("/guilds/{}/channels", guild["id"].as_str().unwrap());
    let channels = call(app, "GET", &uri, None, Some(&ana.token), None).await.body;
    let id_of = |kind: &str| {
        channels.as_array().unwrap().iter().find(|c| c["kind"] == kind).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    (guild, id_of("text"), id_of("voice"))
}

fn token_uri(channel: &str) -> String {
    format!("/channels/{channel}/voice/nexus-token")
}

fn no_nexus_app(db: PgPool) -> Router {
    common::router(common::state_with_nexus(db, None))
}

#[sqlx::test(migrations = "../migrations")]
async fn member_gets_a_token_for_the_voice_room(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let (_, _, voice) = guild(&app, &ana).await;

    let r = call(&app, "POST", &token_uri(&voice), None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["url"], NEXUS_URL);
    assert_eq!(r.body["expires_in"], 300);
    let mut validacao = jsonwebtoken::Validation::new(jsonwebtoken::Algorithm::HS256);
    validacao.required_spec_claims = ["exp".to_owned()].into();
    let p = jsonwebtoken::decode::<call_server::nexus::Permissao>(
        r.body["token"].as_str().unwrap(),
        &jsonwebtoken::DecodingKey::from_secret(NEXUS_SEGREDO.as_bytes()).unwrap(),
        &validacao,
    )
    .expect("token assinado com o segredo do Nexus")
    .claims;
    assert_eq!(p.sub, ana.id, "identidade = id do usuário");
    assert_eq!(p.name, "Fulano", "nome de exibição");
    assert_eq!(p.sala, voice, "sala = id do canal");
    assert!(p.publicar);
}

#[sqlx::test(migrations = "../migrations")]
async fn invite_member_also_gets_a_token(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let bia = user(&app, "bia").await;
    let (guild, _, voice) = guild(&app, &ana).await;
    let invite = invite_path(&app, &ana.token, &guild).await;
    call(&app, "POST", &invite, None, Some(&bia.token), None).await;

    let r = call(&app, "POST", &token_uri(&voice), None, Some(&bia.token), None).await;
    assert_eq!(r.status, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn token_is_refused_outside_voice_channels_of_my_guilds(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let eve = user(&app, "eve").await;
    let (_, text, voice) = guild(&app, &ana).await;

    let r = call(&app, "POST", &token_uri(&voice), None, Some(&eve.token), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "quem não é membro não vê o canal");

    let r = call(&app, "POST", &token_uri(&text), None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "canal de texto não tem chamada");

    let r = call(&app, "POST", &token_uri(&voice), None, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}

/// A sala tem lugar para dez: o 11º não ganha token. Quem já está lá ganha (entrar de novo).
#[sqlx::test(migrations = "../migrations")]
async fn a_full_room_refuses_one_more(db: PgPool) {
    let app = app(db);
    let ana = user(&app, "ana").await;
    let (_, _, voice) = guild(&app, &ana).await;
    for n in 0..10u128 {
        let outro = uuid::Uuid::from_u128(1000 + n).to_string();
        assert_eq!(send_notice(&app, &notice("entrou", &voice, &outro, 1)).await, StatusCode::OK);
    }
    let r = call(&app, "POST", &token_uri(&voice), None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.body);

    let primeiro = uuid::Uuid::from_u128(1000).to_string();
    send_notice(&app, &notice("saiu", &voice, &primeiro, 1)).await;
    let r = call(&app, "POST", &token_uri(&voice), None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_is_off_without_config(db: PgPool) {
    let app = no_nexus_app(db);
    let ana = user(&app, "ana").await;
    let (_, _, voice) = guild(&app, &ana).await;
    let r = call(&app, "POST", &token_uri(&voice), None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let old = format!("/channels/{voice}/voice/token");
    let r = call(&app, "POST", &old, None, Some(&ana.token), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "a rota do LiveKit saiu");
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_notices_need_the_signature(db: PgPool) {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    let app = app(db);
    let corpo = r#"{"evento":"entrou","sala":"s","identidade":"42","quando":1}"#;
    let pedido = |assinatura: &str| {
        Request::post("/nexus/avisos")
            .header("x-nexus-assinatura", assinatura)
            .header("content-type", "application/json")
            .body(Body::from(corpo))
            .unwrap()
    };
    // HMAC-SHA256 de `corpo` com NEXUS_SEGREDO, em base64 url (o que o Nexus manda).
    let boa = "iUMUUCyPmVqCZi8jhY9vnVTJlqoQasKwl5U2p2Lxuwk";
    let r = app.clone().oneshot(pedido(boa)).await.unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    let r = app.clone().oneshot(pedido("AAAA")).await.unwrap();
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
}

/// Um Nexus de mentira: devolve cada texto com "eco: " na frente e fecha quando recebe "fim".
async fn nexus_de_eco() -> String {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let ouvinte = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endereco = ouvinte.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((tcp, _)) = ouvinte.accept().await {
            tokio::spawn(async move {
                let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
                while let Some(Ok(Message::Text(texto))) = ws.next().await {
                    if texto.as_str() == "fim" {
                        let _ = ws.close(None).await;
                        return;
                    }
                    ws.send(Message::text(format!("eco: {texto}"))).await.unwrap();
                }
            });
        }
    });
    format!("ws://{endereco}/rtc")
}

async fn servir_com_nexus(db: PgPool, interno: String) -> std::net::SocketAddr {
    let nexus = call_server::nexus::Nexus::new(NEXUS_URL, NEXUS_SEGREDO.as_bytes());
    servir(db, nexus.com_interno(interno)).await
}

async fn servir(db: PgPool, nexus: call_server::nexus::Nexus) -> std::net::SocketAddr {
    let state = common::state_with_nexus(db, Some(nexus));
    let ouvinte = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endereco = ouvinte.local_addr().unwrap();
    tokio::spawn(axum::serve(ouvinte, common::router(state)).into_future());
    endereco
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_goes_through_the_server(db: PgPool) {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let endereco = servir_com_nexus(db, nexus_de_eco().await).await;
    let (mut ws, _) =
        tokio_tungstenite::connect_async(format!("ws://{endereco}/nexus/rtc")).await.unwrap();
    let espera = std::time::Duration::from_secs(3);

    // Uma oferta grande (muitas faixas) também passa.
    let grande = "v".repeat(200 * 1024);
    for texto in ["{\"tipo\":\"entrar\"}", grande.as_str()] {
        ws.send(Message::text(texto)).await.unwrap();
        let volta = tokio::time::timeout(espera, ws.next()).await.unwrap().unwrap().unwrap();
        assert_eq!(volta, Message::text(format!("eco: {texto}")));
    }

    // O Nexus fecha: o app fica sabendo.
    ws.send(Message::text("fim")).await.unwrap();
    let fim = tokio::time::timeout(espera, ws.next()).await.unwrap();
    assert!(matches!(fim, Some(Ok(Message::Close(_))) | None), "{fim:?}");
}

/// A sinalização fica quieta durante a chamada; sem um ping, o túnel da Cloudflare fechava a
/// conexão e o app caía da chamada uns 2 minutos depois.
#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_pings_the_app_while_quiet(db: PgPool) {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let nexus = call_server::nexus::Nexus::new(NEXUS_URL, NEXUS_SEGREDO.as_bytes())
        .com_interno(nexus_de_eco().await)
        .com_ping(std::time::Duration::from_millis(100));
    let endereco = servir(db, nexus).await;
    let (mut ws, _) =
        tokio_tungstenite::connect_async(format!("ws://{endereco}/nexus/rtc")).await.unwrap();
    let espera = std::time::Duration::from_secs(3);

    // Sem nada mandar, chegam pings seguidos.
    for _ in 0..2 {
        let m = tokio::time::timeout(espera, ws.next()).await.unwrap().unwrap().unwrap();
        assert!(matches!(m, Message::Ping(_)), "{m:?}");
    }

    // E a sinalização continua passando entre eles.
    ws.send(Message::text("oi")).await.unwrap();
    let eco = tokio::time::timeout(espera, async {
        loop {
            match ws.next().await.unwrap().unwrap() {
                Message::Ping(_) => continue,
                outra => return outra,
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(eco, Message::text("eco: oi"));
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_is_503_when_the_nexus_is_down(db: PgPool) {
    // Uma porta que acabou de ficar livre: ninguém atende.
    let livre = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap();
    let endereco = servir_com_nexus(db, format!("ws://{livre}/rtc")).await;
    let erro =
        tokio_tungstenite::connect_async(format!("ws://{endereco}/nexus/rtc")).await.unwrap_err();
    let tokio_tungstenite::tungstenite::Error::Http(resposta) = erro else { panic!("{erro:?}") };
    assert_eq!(resposta.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_is_off_without_config(db: PgPool) {
    let r = call(&no_nexus_app(db), "GET", "/nexus/rtc", None, None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_needs_a_websocket(db: PgPool) {
    let r = call(&app(db), "GET", "/nexus/rtc", None, None, None).await;
    assert!(r.status.is_client_error(), "{}", r.status);
}

/// Um Nexus de mentira para os pedidos do Call: confere a assinatura de cada pedido, guarda os
/// pedidos e responde a presença com `presentes`.
async fn nexus_de_pedidos(
    presentes: Value,
) -> (String, std::sync::Arc<std::sync::Mutex<Vec<Value>>>) {
    use axum::{body::Bytes, http::HeaderMap, routing::post};
    let pedidos = std::sync::Arc::new(std::sync::Mutex::new(Vec::<Value>::new()));
    let guardados = pedidos.clone();
    let app = Router::new().route(
        "/call",
        post(move |headers: HeaderMap, corpo: Bytes| {
            let (pedidos, presentes) = (guardados.clone(), presentes.clone());
            async move {
                let assinatura = headers["x-nexus-assinatura"].to_str().unwrap().to_owned();
                if assinatura != common::sign_notice(&corpo) {
                    return (StatusCode::UNAUTHORIZED, String::new());
                }
                let pedido: Value = serde_json::from_slice(&corpo).unwrap();
                pedidos.lock().unwrap().push(pedido.clone());
                let resposta = match pedido["pedido"].as_str().unwrap() {
                    "remover" => json!({"resposta": "removidos", "quantos": 1}),
                    _ => json!({"resposta": "presenca", "presentes": presentes}),
                };
                (StatusCode::OK, resposta.to_string())
            }
        }),
    );
    let ouvinte = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endereco = ouvinte.local_addr().unwrap();
    tokio::spawn(axum::serve(ouvinte, app).into_future());
    (format!("ws://{endereco}/rtc"), pedidos)
}

/// O Nexus de verdade (sem o de mentira dos outros testes) recebe o pedido de remover assinado,
/// com a sala, a identidade e a hora.
#[sqlx::test(migrations = "../migrations")]
async fn removing_from_the_call_asks_the_nexus(db: PgPool) {
    let (interno, pedidos) = nexus_de_pedidos(json!([])).await;
    let nexus =
        call_server::nexus::Nexus::new(NEXUS_URL, NEXUS_SEGREDO.as_bytes()).com_interno(interno);
    let state = common::state_with_nexus(db, Some(nexus));
    let (canal, usuario) = (uuid::Uuid::from_u128(1), uuid::Uuid::from_u128(2));
    state.rooms.remove(proto::ChannelId(canal), proto::UserId(usuario)).await.unwrap();
    let pedidos = pedidos.lock().unwrap().clone();
    assert_eq!(pedidos.len(), 1);
    assert_eq!(pedidos[0]["pedido"], "remover");
    assert_eq!(pedidos[0]["sala"], canal.to_string());
    assert_eq!(pedidos[0]["identidade"], usuario.to_string());
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();
    assert!(pedidos[0]["quando"].as_u64().unwrap().abs_diff(agora.as_secs()) < 5);
}

/// O Call reiniciou (ou perdeu um aviso): a conferência com a lista do Nexus põe na voz quem está
/// lá e tira quem não está mais.
#[sqlx::test(migrations = "../migrations")]
async fn presence_check_fixes_the_voice_list(db: PgPool) {
    let setup = common::state(db.clone());
    let app = common::router(setup.clone());
    let ana = user(&app, "ana").await;
    let bia = user(&app, "bia").await;
    let (guild, _, voice) = guild(&app, &ana).await;
    let invite = invite_path(&app, &ana.token, &guild).await;
    call(&app, "POST", &invite, None, Some(&bia.token), None).await;

    // O Nexus diz que só a ana está na voz (conexão 7); o Call acha que é a bia.
    let presentes = json!([{"sala": voice, "identidade": ana.id, "participante": 7}]);
    let (interno, _) = nexus_de_pedidos(presentes).await;
    let nexus =
        call_server::nexus::Nexus::new(NEXUS_URL, NEXUS_SEGREDO.as_bytes()).com_interno(interno);
    let mut state = common::state_with_nexus(db, Some(nexus));
    state.voice_states = setup.voice_states.clone();
    state.rooms_presence = setup.rooms_presence.clone();
    send_notice(&app, &notice("entrou", &voice, &bia.id, 3)).await;

    call_server::routes::sync_presence(&state).await.unwrap();
    let guild_id = proto::GuildId(guild["id"].as_str().unwrap().parse().unwrap());
    let na_voz: Vec<String> =
        state.voice_states.guild(guild_id).iter().map(|v| v.user_id.to_string()).collect();
    assert_eq!(na_voz, std::slice::from_ref(&ana.id));
    let ana_id = proto::UserId(ana.id.parse().unwrap());
    let voice_id = proto::ChannelId(voice.parse().unwrap());
    assert_eq!(state.rooms_presence.snapshot(), [(voice_id, ana_id, 7)]);

    // Conferir de novo não muda nada.
    call_server::routes::sync_presence(&state).await.unwrap();
    assert_eq!(state.rooms_presence.snapshot(), [(voice_id, ana_id, 7)]);
}

/// A saída da conexão antiga de quem já entrou de novo (outra janela, a internet piscou) não tira a
/// pessoa da lista de voz; a saída da conexão atual tira.
#[sqlx::test(migrations = "../migrations")]
async fn leaving_an_old_connection_keeps_the_new_one(db: PgPool) {
    let state = common::state(db);
    let app = common::router(state.clone());
    let ana = user(&app, "ana").await;
    let (guild, _, voice) = guild(&app, &ana).await;
    let guild_id = proto::GuildId(guild["id"].as_str().unwrap().parse().unwrap());
    let na_voz = || state.voice_states.guild(guild_id).len();

    send_notice(&app, &notice("entrou", &voice, &ana.id, 3)).await;
    send_notice(&app, &notice("entrou", &voice, &ana.id, 5)).await;
    send_notice(&app, &notice("saiu", &voice, &ana.id, 3)).await;
    assert_eq!(na_voz(), 1, "a conexão 5 continua");
    send_notice(&app, &notice("saiu", &voice, &ana.id, 5)).await;
    assert_eq!(na_voz(), 0);
}

/// A conferência com o Nexus roda sozinha assim que o server sobe.
#[sqlx::test(migrations = "../migrations")]
async fn presence_check_runs_on_start(db: PgPool) {
    let setup = common::state(db.clone());
    let app = common::router(setup.clone());
    let ana = user(&app, "ana").await;
    let (_, _, voice) = guild(&app, &ana).await;
    let presentes = json!([{"sala": voice, "identidade": ana.id, "participante": 7}]);
    let (interno, _) = nexus_de_pedidos(presentes).await;
    let nexus =
        call_server::nexus::Nexus::new(NEXUS_URL, NEXUS_SEGREDO.as_bytes()).com_interno(interno);
    let state = common::state_with_nexus(db, Some(nexus));

    call_server::routes::spawn_presence_sync(state.clone());
    for _ in 0..50 {
        if !state.rooms_presence.snapshot().is_empty() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("a conferência não rodou");
}

/// O Call reiniciou com uma chamada privada em andamento: ela volta da lista do Nexus, e quem está
/// nela consegue entrar de novo e desligar para os dois. Quem só tem a conversa, não.
#[sqlx::test(migrations = "../migrations")]
async fn a_private_call_survives_a_restart(db: PgPool) {
    let app = common::router(common::state(db.clone()));
    let (ana, bia) = (user(&app, "ana").await, user(&app, "bia").await);
    let teo = user(&app, "teo").await;
    let mut dms = Vec::new();
    for (other, name) in [(&bia, "bia"), (&teo, "teo")] {
        let pedido = json!({"username": name});
        call(&app, "POST", "/friends/requests", Some(pedido), Some(&ana.token), None).await;
        let accept = format!("/friends/requests/{}/accept", ana.id);
        call(&app, "POST", &accept, None, Some(&other.token), None).await;
        let r =
            call(&app, "POST", "/dms", Some(json!({"user_id": other.id})), Some(&ana.token), None)
                .await;
        dms.push(r.body["channel_id"].as_str().unwrap().to_owned());
    }

    let presentes = json!([
        {"sala": dms[0], "identidade": ana.id, "participante": 7},
        {"sala": dms[0], "identidade": bia.id, "participante": 8},
        {"sala": "outra coisa", "identidade": "ninguém", "participante": 9},
    ]);
    let (interno, _) = nexus_de_pedidos(presentes).await;
    let nexus =
        call_server::nexus::Nexus::new(NEXUS_URL, NEXUS_SEGREDO.as_bytes()).com_interno(interno);
    let state = common::state_with_nexus(db, Some(nexus));
    let app = common::router(state.clone());
    let token = |dm: &str, u: &User| {
        let (app, uri, token) =
            (app.clone(), format!("/channels/{dm}/voice/nexus-token"), u.token.clone());
        async move { call(&app, "POST", &uri, None, Some(&token), None).await.status }
    };
    assert_eq!(token(&dms[0], &ana).await, StatusCode::FORBIDDEN, "o servidor acabou de subir");

    call_server::routes::spawn_presence_sync(state.clone());
    let in_room = || state.rooms_presence.snapshot().len();
    for _ in 0..50 {
        if in_room() == 2 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(token(&dms[0], &ana).await, StatusCode::OK);
    assert_eq!(token(&dms[0], &bia).await, StatusCode::OK);
    assert_eq!(token(&dms[1], &teo).await, StatusCode::FORBIDDEN);

    let hang_up = format!("/dms/{}/call/end", dms[0]);
    let r = call(&app, "POST", &hang_up, None, Some(&bia.token), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    // A lista do Nexus ainda tem os dois saindo: a chamada não volta.
    call_server::routes::sync_presence(&state).await.unwrap();
    assert_eq!(token(&dms[0], &ana).await, StatusCode::FORBIDDEN);
}
