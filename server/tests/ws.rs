//! Testes de integração do WebSocket: um servidor de verdade numa porta livre e clients WS reais.

mod common;

use std::{net::SocketAddr, time::Duration};

use axum::{Router, http::StatusCode};
use common::{app, call, invite_path, notice, register, router, send_notice, state};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::net::TcpStream;
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{self, Message, client::IntoClientRequest, http::HeaderValue},
};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Quanto esperar por um evento que deve chegar, e por silêncio quando nada deve chegar.
const WAIT: Duration = Duration::from_secs(3);
const SILENCE: Duration = Duration::from_millis(300);

struct Server {
    app: Router,
    addr: SocketAddr,
}

/// Sobe o mesmo router numa porta livre. As chamadas REST usam o mesmo estado (o mesmo hub).
async fn serve(db: PgPool) -> Server {
    serve_app(app(db)).await
}

async fn serve_app(app: Router) -> Server {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app.clone()).into_future());
    Server { app, addr }
}

struct User {
    token: String,
    id: String,
}

async fn user(server: &Server, name: &str) -> User {
    let r = register(&server.app, name).await;
    assert_eq!(r.status, StatusCode::CREATED);
    User {
        token: r.body["access_token"].as_str().unwrap().to_owned(),
        id: r.body["user"]["id"].as_str().unwrap().to_owned(),
    }
}

async fn rest(server: &Server, u: &User, method: &str, uri: &str, body: Option<Value>) -> Value {
    let r = call(&server.app, method, uri, body, Some(&u.token), None).await;
    assert!(r.status.is_success(), "{method} {uri}: {} {}", r.status, r.body);
    r.body
}

/// Envia uma faixa de um segundo e devolve o id dela.
async fn upload_track(server: &Server, u: &User, guild: &str) -> Value {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;
    let mut audio = vec![0; 50 * proto::music::PACKET_BYTES];
    audio
        .iter_mut()
        .step_by(proto::music::PACKET_BYTES)
        .for_each(|b| *b = proto::music::PACKET_TOC);
    let req = Request::post(format!("/guilds/{guild}/music?title=Aurora"))
        .header("authorization", format!("Bearer {}", u.token))
        .header("content-type", "application/octet-stream")
        .body(Body::from(audio))
        .unwrap();
    let res = server.app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = axum::body::to_bytes(res.into_body(), 10_000).await.unwrap();
    serde_json::from_slice::<Value>(&body).unwrap()["id"].clone()
}

async fn ticket(server: &Server, u: &User) -> String {
    let body = rest(server, u, "POST", "/ws/ticket", None).await;
    assert_eq!(body["expires_in"], 30);
    body["ticket"].as_str().unwrap().to_owned()
}

async fn open(server: &Server, ticket: &str) -> Result<Socket, tungstenite::Error> {
    let url = format!("ws://{}/ws?ticket={ticket}", server.addr);
    connect_async(url).await.map(|(socket, _)| socket)
}

/// Como o [`open`], pelo navegador de quem visita um site.
async fn open_from_a_site(server: &Server, ticket: &str) -> Result<Socket, tungstenite::Error> {
    let mut req = format!("ws://{}/ws?ticket={ticket}", server.addr).into_client_request().unwrap();
    req.headers_mut().insert("Origin", HeaderValue::from_static("http://site-malicioso.example"));
    connect_async(req).await.map(|(socket, _)| socket)
}

/// Status HTTP de um upgrade recusado.
fn rejected_status(result: Result<Socket, tungstenite::Error>) -> u16 {
    match result {
        Err(tungstenite::Error::Http(res)) => res.status().as_u16(),
        Err(other) => panic!("erro inesperado: {other}"),
        Ok(_) => panic!("o upgrade deveria ter sido recusado"),
    }
}

struct Client {
    socket: Socket,
}

impl Client {
    /// Conecta e confere o `HELLO`.
    async fn connect(server: &Server, u: &User) -> Self {
        let socket = open(server, &ticket(server, u).await).await.unwrap();
        let mut client = Self { socket };
        let hello = client.next().await;
        assert_eq!(hello["t"], "HELLO");
        assert_eq!(hello["d"]["heartbeat_interval_ms"], 30_000);
        assert_eq!(hello["d"]["user_id"], u.id.as_str());
        assert_eq!(hello["d"]["message_ttl_days"], 30);
        client
    }

    async fn send(&mut self, event: Value) {
        self.socket.send(Message::text(event.to_string())).await.unwrap();
    }

    /// Próximo evento de texto, com prazo.
    async fn next(&mut self) -> Value {
        loop {
            let msg = tokio::time::timeout(WAIT, self.socket.next())
                .await
                .expect("nenhum evento chegou no prazo")
                .expect("conexão fechada")
                .unwrap();
            if let Message::Text(text) = msg {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }

    /// Próximo evento do tipo `t`, pulando os outros (ex.: presença).
    async fn next_of(&mut self, t: &str) -> Value {
        loop {
            let event = self.next().await;
            if event["t"] == t {
                return event;
            }
        }
    }

    /// Nenhum evento chega num intervalo curto.
    async fn assert_silent(&mut self) {
        if let Ok(Some(Ok(Message::Text(text)))) =
            tokio::time::timeout(SILENCE, self.socket.next()).await
        {
            panic!("evento inesperado: {text}");
        }
    }

    /// O servidor fecha a conexão sem mandar mais nada.
    async fn assert_closed(&mut self) {
        let end = tokio::time::timeout(WAIT, self.socket.next()).await.expect("continua aberta");
        assert!(!matches!(end, Some(Ok(Message::Text(_)))), "evento inesperado: {end:?}");
    }

    async fn subscribe(&mut self, guild: &str) -> Value {
        self.send(json!({"t": "SUBSCRIBE", "d": {"guild_id": guild}})).await;
        self.next_of_any(&["SUBSCRIBED", "ERROR"]).await
    }

    async fn next_of_any(&mut self, ts: &[&str]) -> Value {
        loop {
            let event = self.next().await;
            if ts.iter().any(|t| event["t"] == *t) {
                return event;
            }
        }
    }
}

/// Servidor com a ana (dona) e a bia (membro). Devolve o id do servidor e do canal de texto.
async fn guild_with_two_members(server: &Server, ana: &User, bia: &User) -> (String, String) {
    let guild = rest(server, ana, "POST", "/guilds", Some(json!({"name": "Amigos"}))).await;
    let invite = invite_path(&server.app, &ana.token, &guild).await;
    rest(server, bia, "POST", &invite, None).await;
    let g = guild["id"].as_str().unwrap().to_owned();
    let channels = rest(server, ana, "GET", &format!("/guilds/{g}/channels"), None).await;
    let text = channels.as_array().unwrap().iter().find(|c| c["kind"] == "text").unwrap();
    (g, text["id"].as_str().unwrap().to_owned())
}

#[sqlx::test(migrations = "../migrations")]
async fn ticket_is_required_single_use_and_origin_checked(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;

    assert_eq!(rejected_status(open(&server, "inventado").await), 401);

    let t = ticket(&server, &ana).await;
    assert_eq!(rejected_status(open_from_a_site(&server, &t).await), 403);

    let t = ticket(&server, &ana).await;
    assert!(open(&server, &t).await.is_ok());
    assert_eq!(rejected_status(open(&server, &t).await), 401, "ticket já usado");

    let r = call(&server.app, "POST", "/ws/ticket", None, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "ticket exige Bearer");
}

#[sqlx::test(migrations = "../migrations")]
async fn heartbeat_is_acknowledged_and_bad_events_do_not_close(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let mut ws = Client::connect(&server, &ana).await;

    ws.send(json!({"t": "HEARTBEAT"})).await;
    assert_eq!(ws.next().await["t"], "HEARTBEAT_ACK");

    ws.socket.send(Message::text("isso não é json")).await.unwrap();
    let err = ws.next().await;
    assert_eq!(err["t"], "ERROR");
    assert_eq!(err["d"]["code"], "validation");

    ws.send(json!({"t": "HEARTBEAT"})).await;
    assert_eq!(ws.next().await["t"], "HEARTBEAT_ACK", "a conexão continua viva");
}

#[sqlx::test(migrations = "../migrations")]
async fn messages_reach_members_and_not_outsiders(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let eve = user(&server, "eve").await;
    let (g, channel) = guild_with_two_members(&server, &ana, &bia).await;

    let mut ws_ana = Client::connect(&server, &ana).await;
    let mut ws_bia = Client::connect(&server, &bia).await;
    let mut ws_eve = Client::connect(&server, &eve).await;
    assert_eq!(ws_ana.subscribe(&g).await["t"], "SUBSCRIBED");
    assert_eq!(ws_bia.subscribe(&g).await["t"], "SUBSCRIBED");

    let denied = ws_eve.subscribe(&g).await;
    assert_eq!(denied["t"], "ERROR");
    assert_eq!(denied["d"]["code"], "not_found");

    let body = json!({"content": "olá, bia!"});
    let sent =
        rest(&server, &ana, "POST", &format!("/channels/{channel}/messages"), Some(body)).await;

    for ws in [&mut ws_bia, &mut ws_ana] {
        let event = ws.next_of("MESSAGE_CREATE").await;
        assert_eq!(event["d"], sent, "o evento é a mesma mensagem que o REST devolveu");
        assert_eq!(event["d"]["author"]["username"], "ana");
    }
    ws_eve.assert_silent().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn typing_reaches_the_others(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, channel) = guild_with_two_members(&server, &ana, &bia).await;

    let mut ws_ana = Client::connect(&server, &ana).await;
    let mut ws_bia = Client::connect(&server, &bia).await;
    ws_ana.subscribe(&g).await;
    ws_bia.subscribe(&g).await;

    ws_bia.send(json!({"t": "TYPING_START", "d": {"channel_id": channel}})).await;
    let typing = ws_ana.next_of("TYPING_START").await;
    assert_eq!(typing["d"]["user_id"], bia.id.as_str());
    assert_eq!(typing["d"]["channel_id"], channel.as_str());
    assert_eq!(typing["d"]["guild_id"], g.as_str());
    ws_bia.assert_silent().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn presence_goes_online_and_offline(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;

    let mut ws_ana = Client::connect(&server, &ana).await;
    let subscribed = ws_ana.subscribe(&g).await;
    assert_eq!(subscribed["d"]["online"], json!([ana.id]));

    let mut ws_bia = Client::connect(&server, &bia).await;
    let subscribed = ws_bia.subscribe(&g).await;
    let online = subscribed["d"]["online"].as_array().unwrap();
    assert_eq!(online.len(), 2);

    let event = ws_ana.next_of("PRESENCE_UPDATE").await;
    assert_eq!(event["d"]["user_id"], bia.id.as_str());
    assert_eq!(event["d"]["status"], "online");

    ws_bia.socket.close(None).await.unwrap();
    let event = ws_ana.next_of("PRESENCE_UPDATE").await;
    assert_eq!(event["d"]["user_id"], bia.id.as_str());
    assert_eq!(event["d"]["status"], "offline");
}

#[sqlx::test(migrations = "../migrations")]
async fn oversized_message_closes_the_connection(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let mut ws = Client::connect(&server, &ana).await;
    let _ = ws.socket.send(Message::text("x".repeat(64 * 1024 + 1))).await;
    let next = tokio::time::timeout(WAIT, ws.socket.next()).await.expect("a conexão segue aberta");
    assert!(!matches!(next, Some(Ok(Message::Text(_)))), "não responde: {next:?}");
}

#[sqlx::test(migrations = "../migrations")]
async fn leaving_the_guild_stops_its_events(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, channel) = guild_with_two_members(&server, &ana, &bia).await;

    let mut ws_ana = Client::connect(&server, &ana).await;
    let mut ws_bia = Client::connect(&server, &bia).await;
    ws_ana.subscribe(&g).await;
    ws_bia.subscribe(&g).await;
    ws_ana.next_of("PRESENCE_UPDATE").await;

    rest(&server, &bia, "DELETE", &format!("/guilds/{g}/members/@me"), None).await;
    let event = ws_ana.next_of("PRESENCE_UPDATE").await;
    assert_eq!(event["d"]["status"], "offline");

    let body = json!({"content": "a bia saiu"});
    rest(&server, &ana, "POST", &format!("/channels/{channel}/messages"), Some(body)).await;
    ws_ana.next_of("MESSAGE_CREATE").await;
    ws_bia.assert_silent().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn messages_survive_a_server_restart(db: PgPool) {
    let server = serve(db.clone()).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (_, channel) = guild_with_two_members(&server, &ana, &bia).await;
    let uri = format!("/channels/{channel}/messages");
    rest(&server, &ana, "POST", &uri, Some(json!({"content": "antes do restart"}))).await;
    drop(server);

    // Estado novo (hub, tickets) sobre o mesmo banco, como depois de reiniciar o processo.
    let restarted = serve(db).await;
    let history = rest(&restarted, &bia, "GET", &uri, None).await;
    assert_eq!(history[0]["content"], "antes do restart");
}

// --- Estado de voz: avisos do Nexus e VOICE_STATE_UPDATE -------------------------------------

/// Canal de voz padrão do servidor.
async fn voice_channel(server: &Server, u: &User, guild: &str) -> String {
    let channels = rest(server, u, "GET", &format!("/guilds/{guild}/channels"), None).await;
    let voice = channels.as_array().unwrap().iter().find(|c| c["kind"] == "voice").unwrap();
    voice["id"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = "../migrations")]
async fn members_follow_the_player_and_latecomers_get_it_whole(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;
    let voice = voice_channel(&server, &ana, &g).await;
    let track = upload_track(&server, &ana, &g).await;

    let mut ws_bia = Client::connect(&server, &bia).await;
    assert_eq!(ws_bia.subscribe(&g).await["d"]["music"], json!([]));
    let joined = participant_event("entrou", &voice, &ana, 1);
    assert_eq!(nexus(&server, joined, true).await, StatusCode::OK);
    let add = json!({"command": "add", "tracks": [track]});
    rest(&server, &ana, "POST", &format!("/guilds/{g}/music/player"), Some(add)).await;

    let update = ws_bia.next_of("MUSIC_UPDATE").await;
    assert_eq!(update["d"]["guild_id"], g.as_str());
    assert_eq!(update["d"]["channel_id"], voice.as_str());
    assert_eq!(update["d"]["player"]["items"][0]["track_id"], track);

    let mut late = Client::connect(&server, &bia).await;
    let subscribed = late.subscribe(&g).await;
    let rooms = subscribed["d"]["music"].as_array().unwrap();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0]["channel_id"], voice.as_str());
    assert_eq!(rooms[0]["player"]["playing"], true);
}

/// Um aviso do Nexus: assinado como ele manda, ou com uma assinatura errada.
async fn nexus(server: &Server, body: Value, sign: bool) -> StatusCode {
    if sign {
        return send_notice(&server.app, &body).await;
    }
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;
    let req = Request::post("/nexus/avisos")
        .header("x-nexus-assinatura", "AAAA")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    server.app.clone().oneshot(req).await.unwrap().status()
}

fn participant_event(evento: &str, room: &str, user: &User, participante: u64) -> Value {
    notice(evento, room, &user.id, participante)
}

#[sqlx::test(migrations = "../migrations")]
async fn notices_require_the_nexus_signature(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let body = participant_event("entrou", "00000000-0000-0000-0000-000000000000", &ana, 1);
    assert_eq!(nexus(&server, body.clone(), false).await, StatusCode::UNAUTHORIZED);
    assert_eq!(nexus(&server, body, true).await, StatusCode::OK, "sala desconhecida é ignorada");
    let r = call(&server.app, "POST", "/livekit/webhook", Some(json!({})), None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "o webhook do LiveKit saiu");
}

#[sqlx::test(migrations = "../migrations")]
async fn members_see_who_is_in_voice_with_mute_and_deaf(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;
    let voice = voice_channel(&server, &ana, &g).await;

    let mut ws_ana = Client::connect(&server, &ana).await;
    let mut ws_bia = Client::connect(&server, &bia).await;
    ws_ana.subscribe(&g).await;
    ws_bia.subscribe(&g).await;

    // A bia entra pelo Nexus.
    let joined = participant_event("entrou", &voice, &bia, 11);
    assert_eq!(nexus(&server, joined, true).await, StatusCode::OK);
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(update["d"]["user_id"], bia.id.as_str());
    assert_eq!(update["d"]["channel_id"], voice.as_str());
    assert_eq!(update["d"]["muted"], false);
    assert!(update["d"]["call_ms"].is_u64(), "o tempo da chamada: {update}");

    // A bia muta e liga o deaf; a ana vê.
    ws_bia.send(json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": voice, "muted": true, "deafened": true}})).await;
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(
        (update["d"]["muted"].clone(), update["d"]["deafened"].clone()),
        (json!(true), json!(true))
    );

    // A bia sai de perto há um minuto; a ana vê, e quem chega depois também.
    ws_bia.send(json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": voice, "muted": true, "deafened": true, "away_ms": 60_000}})).await;
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert!(update["d"]["away_ms"].as_u64().is_some_and(|ms| (60_000..120_000).contains(&ms)));

    // Quem se inscreve depois recebe o estado no SUBSCRIBED.
    let mut ws_ana2 = Client::connect(&server, &ana).await;
    let subscribed = ws_ana2.subscribe(&g).await;
    let states = subscribed["d"]["voice"].as_array().unwrap();
    assert_eq!(states.len(), 1);
    assert_eq!(states[0]["user_id"], bia.id.as_str());
    assert_eq!(states[0]["deafened"], true);
    assert!(states[0]["call_ms"].is_u64(), "quem está fora também vê o tempo");
    assert!(states[0]["away_ms"].is_u64(), "e que ela está ausente");

    const DAY: u64 = 86_400_000;
    // Voltou. Um tempo absurdo vira um dia.
    ws_bia.send(json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": voice, "muted": true, "deafened": true}})).await;
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(update["d"]["away_ms"], Value::Null);
    ws_bia.send(json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": voice, "muted": true, "deafened": true, "away_ms": u64::MAX}})).await;
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert!(
        update["d"]["away_ms"].as_u64().is_some_and(|ms| (DAY..DAY + 60_000).contains(&ms)),
        "{update}"
    );

    // A saída de uma conexão antiga (ela entrou de novo) não tira a bia; a da conexão atual tira.
    let stale = participant_event("saiu", &voice, &bia, 10);
    nexus(&server, stale, true).await;
    let left = participant_event("saiu", &voice, &bia, 11);
    nexus(&server, left, true).await;
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(update["d"]["user_id"], bia.id.as_str());
    assert_eq!(update["d"]["channel_id"], Value::Null, "a primeira atualização já é a saída");
    assert_eq!(update["d"]["call_ms"], Value::Null);
}

#[sqlx::test(migrations = "../migrations")]
async fn deleting_the_voice_channel_takes_everyone_out(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;
    let voice = voice_channel(&server, &ana, &g).await;
    let mut ws_ana = Client::connect(&server, &ana).await;
    ws_ana.subscribe(&g).await;

    nexus(&server, participant_event("entrou", &voice, &bia, 1), true).await;
    ws_ana.next_of("VOICE_STATE_UPDATE").await;
    rest(&server, &ana, "DELETE", &format!("/channels/{voice}"), None).await;
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(update["d"]["user_id"], bia.id.as_str());
    assert_eq!(update["d"]["channel_id"], Value::Null);
}

#[sqlx::test(migrations = "../migrations")]
async fn client_declared_channel_and_validation(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let eve = user(&server, "eve").await;
    let (g, text) = guild_with_two_members(&server, &ana, &bia).await;
    let voice = voice_channel(&server, &ana, &g).await;

    let mut ws_ana = Client::connect(&server, &ana).await;
    let mut ws_bia = Client::connect(&server, &bia).await;
    let mut ws_eve = Client::connect(&server, &eve).await;
    ws_ana.subscribe(&g).await;

    // Depois de um restart do servidor, o client diz onde está e volta a aparecer.
    ws_bia.send(json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": voice, "muted": false, "deafened": false}})).await;
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(update["d"]["channel_id"], voice.as_str());

    // Saindo da chamada, o client avisa e sai da lista.
    ws_bia.send(json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": null, "muted": false, "deafened": false}})).await;
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(update["d"]["channel_id"], Value::Null);

    // Canal de texto não é de voz; e quem está fora não entra na voz do servidor.
    ws_bia.send(json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": text, "muted": false, "deafened": false}})).await;
    let err = ws_bia.next_of("ERROR").await;
    assert_eq!(err["d"]["code"], "validation");
    ws_eve.send(json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": voice, "muted": false, "deafened": false}})).await;
    let err = ws_eve.next_of("ERROR").await;
    assert_eq!(err["d"]["code"], "not_found");
    ws_ana.assert_silent().await;
}

/// A bia caiu da voz, o app dela reconectou dizendo que ainda estava lá e fechou sem voltar: ela sai
/// da lista de todos, e quem está na sala do Nexus fica.
#[sqlx::test(migrations = "../migrations")]
async fn who_never_came_back_to_the_room_leaves_the_list(db: PgPool) {
    let app_state = state(db);
    let server = serve_app(router(app_state.clone())).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;
    let voice = voice_channel(&server, &ana, &g).await;
    let mut ws_ana = Client::connect(&server, &ana).await;
    ws_ana.subscribe(&g).await;
    let mut ws_bia = Client::connect(&server, &bia).await;

    for (evento, quem, participante) in
        [("entrou", &ana, 1), ("entrou", &bia, 2), ("saiu", &bia, 2)]
    {
        let body = participant_event(evento, &voice, quem, participante);
        assert_eq!(nexus(&server, body, true).await, StatusCode::OK);
        ws_ana.next_of("VOICE_STATE_UPDATE").await;
    }
    ws_bia.send(json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": voice, "muted": false, "deafened": false}})).await;
    let back = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(back["d"]["channel_id"], voice.as_str());
    drop(ws_bia);
    tokio::time::sleep(Duration::from_millis(200)).await;

    call_server::routes::expire_unconfirmed(&app_state, std::time::Instant::now());
    ws_ana.assert_silent().await;
    let later = std::time::Instant::now() + Duration::from_secs(61);
    call_server::routes::expire_unconfirmed(&app_state, later);
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(update["d"]["user_id"], bia.id.as_str());
    assert_eq!(update["d"]["channel_id"], Value::Null);
    let listed = ws_ana.subscribe(&g).await["d"]["voice"].clone();
    assert_eq!(listed.as_array().unwrap().len(), 1);
    assert_eq!(listed[0]["user_id"], ana.id.as_str());
}

/// A mesma conta na chamada pelo celular e com o app aberto no PC.
#[sqlx::test(migrations = "../migrations")]
async fn a_second_device_does_not_erase_the_one_in_the_call(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;
    let voice = voice_channel(&server, &ana, &g).await;
    let state = |channel: Option<&str>, muted: bool| json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": channel, "muted": muted, "deafened": false}});
    let mut ws_ana = Client::connect(&server, &ana).await;
    ws_ana.subscribe(&g).await;
    let mut phone = Client::connect(&server, &bia).await;
    let mut pc = Client::connect(&server, &bia).await;

    phone.send(state(Some(&voice), false)).await;
    ws_ana.next_of("VOICE_STATE_UPDATE").await;
    phone.send(state(Some(&voice), true)).await;
    assert_eq!(ws_ana.next_of("VOICE_STATE_UPDATE").await["d"]["muted"], true);

    // O PC reconecta e diz que não está em chamada nenhuma.
    pc.send(state(None, false)).await;
    ws_ana.assert_silent().await;

    // O celular caiu: o que vale volta a ser o do PC.
    drop(phone);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    pc.send(state(None, true)).await;
    assert_eq!(ws_ana.next_of("VOICE_STATE_UPDATE").await["d"]["channel_id"], Value::Null);
}

/// Depois de um restart, o servidor não lembra os sons de ninguém: quem volta a aparecer pelo
/// próprio client ainda entra com o som que escolheu.
#[sqlx::test(migrations = "../migrations")]
async fn client_declared_channel_carries_the_join_sound(db: PgPool) {
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    let server = serve(db.clone()).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;
    let voice = voice_channel(&server, &ana, &g).await;

    // 0,2 s de som alto em PCM de 16 bits.
    let pcm: Vec<u8> =
        [20_000_i16, -20_000].repeat(2_400).iter().flat_map(|s| s.to_le_bytes()).collect();
    let req = Request::put("/users/@me/sounds/join")
        .header("authorization", format!("Bearer {}", bia.token))
        .header("content-type", "application/octet-stream")
        .body(Body::from(pcm))
        .unwrap();
    let res = server.app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = res.into_body().collect().await.unwrap().to_bytes();
    let sound = serde_json::from_slice::<Value>(&body).unwrap()["join"]["id"].clone();
    assert!(sound.is_string());

    // O restart: a mesma base, a memória vazia.
    let server = serve(db).await;
    let mut ws_ana = Client::connect(&server, &ana).await;
    let mut ws_bia = Client::connect(&server, &bia).await;
    ws_ana.subscribe(&g).await;
    ws_bia.send(json!({"t": "VOICE_STATE_UPDATE", "d": {"channel_id": voice, "muted": false, "deafened": false}})).await;
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(update["d"]["join_sound"], sound);
}

#[sqlx::test(migrations = "../migrations")]
async fn leaving_the_guild_leaves_its_voice(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;
    let voice = voice_channel(&server, &ana, &g).await;
    let mut ws_ana = Client::connect(&server, &ana).await;
    ws_ana.subscribe(&g).await;

    nexus(&server, participant_event("entrou", &voice, &bia, 1), true).await;
    ws_ana.next_of("VOICE_STATE_UPDATE").await;
    rest(&server, &bia, "DELETE", &format!("/guilds/{g}/members/@me"), None).await;
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(update["d"]["channel_id"], Value::Null);
}

#[sqlx::test(migrations = "../migrations")]
async fn role_change_reaches_the_guild_members_only(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let eve = user(&server, "eve").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;
    rest(&server, &eve, "POST", "/guilds", Some(json!({"name": "Outro"}))).await;

    let mut ws_bia = Client::connect(&server, &bia).await;
    let mut ws_eve = Client::connect(&server, &eve).await;
    assert_eq!(ws_bia.subscribe(&g).await["t"], "SUBSCRIBED");

    let uri = format!("/guilds/{g}/members/{}/role", bia.id);
    rest(&server, &ana, "PUT", &uri, Some(json!({"role": "moderator"}))).await;

    let event = ws_bia.next_of("GUILD_MEMBER_UPDATE").await;
    assert_eq!(
        event["d"],
        json!({"guild_id": g, "user_id": bia.id, "role": "moderator", "timeout_until": null})
    );
    ws_eve.assert_silent().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn kicked_member_is_told_and_stops_receiving(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, text) = guild_with_two_members(&server, &ana, &bia).await;
    let voice = voice_channel(&server, &ana, &g).await;
    let mut ws_ana = Client::connect(&server, &ana).await;
    let mut ws_bia = Client::connect(&server, &bia).await;
    ws_ana.subscribe(&g).await;
    ws_bia.subscribe(&g).await;
    nexus(&server, participant_event("entrou", &voice, &bia, 1), true).await;
    ws_ana.next_of("VOICE_STATE_UPDATE").await;
    ws_bia.next_of("VOICE_STATE_UPDATE").await;

    rest(&server, &ana, "DELETE", &format!("/guilds/{g}/members/{}", bia.id), None).await;
    let removed = json!({"guild_id": g, "user_id": bia.id});
    assert_eq!(ws_bia.next_of("GUILD_MEMBER_REMOVE").await["d"], removed);
    assert_eq!(ws_ana.next_of("GUILD_MEMBER_REMOVE").await["d"], removed);
    // Estava na voz: sai dela.
    let update = ws_ana.next_of("VOICE_STATE_UPDATE").await;
    assert_eq!(update["d"]["channel_id"], Value::Null);

    // Sem reconectar, a conexão da bia não recebe mais nada do servidor.
    let msg = Some(json!({"content": "só para quem ficou"}));
    rest(&server, &ana, "POST", &format!("/channels/{text}/messages"), msg).await;
    ws_ana.next_of("MESSAGE_CREATE").await;
    ws_bia.assert_silent().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn leaving_tells_the_others_but_not_the_one_who_left(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;
    let mut ws_ana = Client::connect(&server, &ana).await;
    let mut ws_bia = Client::connect(&server, &bia).await;
    ws_ana.subscribe(&g).await;
    ws_bia.subscribe(&g).await;

    rest(&server, &bia, "DELETE", &format!("/guilds/{g}/members/@me"), None).await;
    let event = ws_ana.next_of("GUILD_MEMBER_REMOVE").await;
    assert_eq!(event["d"], json!({"guild_id": g, "user_id": bia.id}));
    ws_bia.assert_silent().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn guild_changes_and_deletion_reach_the_members(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let (g, _) = guild_with_two_members(&server, &ana, &bia).await;
    let mut ws_bia = Client::connect(&server, &bia).await;
    ws_bia.subscribe(&g).await;

    let switches = Some(json!({"kick": true}));
    rest(&server, &ana, "PATCH", &format!("/guilds/{g}/moderation"), switches).await;
    assert_eq!(ws_bia.next_of("GUILD_UPDATE").await["d"]["moderation"]["kick"], true);
    let name = Some(json!({"name": "Nossos"}));
    rest(&server, &ana, "PATCH", &format!("/guilds/{g}"), name).await;
    assert_eq!(ws_bia.next_of("GUILD_UPDATE").await["d"]["name"], "Nossos");
    let owner = Some(json!({"user_id": bia.id}));
    rest(&server, &ana, "PUT", &format!("/guilds/{g}/owner"), owner).await;
    assert_eq!(ws_bia.next_of("GUILD_UPDATE").await["d"]["owner_id"], bia.id.as_str());

    rest(&server, &bia, "DELETE", &format!("/guilds/{g}"), None).await;
    assert_eq!(ws_bia.next_of("GUILD_DELETE").await["d"], json!({"guild_id": g}));
}

#[sqlx::test(migrations = "../migrations")]
async fn a_new_member_reaches_the_list_once(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let guild = rest(&server, &ana, "POST", "/guilds", Some(json!({"name": "Amigos"}))).await;
    let g = guild["id"].as_str().unwrap();
    let mut ws_ana = Client::connect(&server, &ana).await;
    ws_ana.subscribe(g).await;

    let invite = invite_path(&server.app, &ana.token, &guild).await;
    rest(&server, &bia, "POST", &invite, None).await;
    let added = ws_ana.next_of("GUILD_MEMBER_ADD").await;
    assert_eq!(added["d"]["guild_id"], g);
    assert_eq!(added["d"]["member"]["user"]["id"], bia.id.as_str());
    assert_eq!(added["d"]["member"]["role"], "member");
    assert_eq!(added["d"]["member"]["is_owner"], false);

    // O mesmo convite de novo não muda nada: nenhum aviso.
    rest(&server, &bia, "POST", &invite, None).await;
    rest(&server, &ana, "PATCH", &format!("/guilds/{g}"), Some(json!({"name": "Nossos"}))).await;
    assert_eq!(
        ws_ana.next_of_any(&["GUILD_MEMBER_ADD", "GUILD_UPDATE"]).await["t"],
        "GUILD_UPDATE"
    );
}

// --- Governança: restrições de canal (issue 04) ----------------------------------------------

#[sqlx::test(migrations = "../migrations")]
async fn restricted_typing_is_not_broadcast_and_members_learn_of_new_restrictions(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let bia = user(&server, "bia").await;
    let eve = user(&server, "eve").await;
    let (g, channel) = guild_with_two_members(&server, &ana, &bia).await;
    let other = rest(&server, &eve, "POST", "/guilds", Some(json!({"name": "Outro"}))).await;

    let mut ws_ana = Client::connect(&server, &ana).await;
    let mut ws_bia = Client::connect(&server, &bia).await;
    let mut ws_eve = Client::connect(&server, &eve).await;
    ws_ana.subscribe(&g).await;
    ws_bia.subscribe(&g).await;
    ws_eve.subscribe(other["id"].as_str().unwrap()).await;

    let body = json!([{"target": {"user": bia.id}, "deny_send": true}]);
    rest(&server, &ana, "PUT", &format!("/channels/{channel}/restrictions"), Some(body)).await;
    for ws in [&mut ws_ana, &mut ws_bia] {
        let event = ws.next_of("CHANNEL_PERMISSIONS_UPDATE").await;
        assert_eq!(event["d"], json!({"guild_id": g, "channel_id": channel}));
    }
    ws_eve.assert_silent().await;

    // A bia não pode escrever ali: o "digitando" dela não chega a ninguém.
    ws_bia.send(json!({"t": "TYPING_START", "d": {"channel_id": channel}})).await;
    ws_ana.assert_silent().await;
    ws_bia.assert_silent().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn burst_of_events_is_rate_limited_but_heartbeat_is_not(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let guild = rest(&server, &ana, "POST", "/guilds", Some(json!({"name": "Amigos"}))).await;
    let g = guild["id"].as_str().unwrap();
    let mut ws = Client::connect(&server, &ana).await;

    // Bem acima da folga (60): mesmo com o saldo enchendo durante a rajada, alguns são recusados.
    for _ in 0..90 {
        ws.send(json!({"t": "SUBSCRIBE", "d": {"guild_id": g}})).await;
    }
    let err = ws.next_of("ERROR").await;
    assert_eq!(err["d"]["code"], "rate_limited");

    ws.send(json!({"t": "HEARTBEAT"})).await;
    ws.next_of("HEARTBEAT_ACK").await;
}

#[sqlx::test(migrations = "../migrations")]
async fn friend_updates_and_presence_reach_only_friends(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia, caio) =
        (user(&server, "ana").await, user(&server, "bia").await, user(&server, "caio").await);
    // O caio divide um servidor com a ana, mas não é amigo dela.
    guild_with_two_members(&server, &ana, &caio).await;
    let mut a = Client::connect(&server, &ana).await;
    let mut b = Client::connect(&server, &bia).await;
    let mut c = Client::connect(&server, &caio).await;

    rest(&server, &ana, "POST", "/friends/requests", Some(json!({"username": "bia"}))).await;
    let event = b.next_of("FRIEND_UPDATE").await;
    assert_eq!(event["d"]["relation"], "incoming");
    assert_eq!(event["d"]["user"]["id"], ana.id.as_str());
    assert_eq!(a.next_of("FRIEND_UPDATE").await["d"]["relation"], "outgoing");

    rest(&server, &bia, "POST", &format!("/friends/requests/{}/accept", ana.id), None).await;
    let event = a.next_of("FRIEND_UPDATE").await;
    assert_eq!(event["d"]["relation"], "friend");
    assert_eq!(event["d"]["online"], true, "a bia está conectada");
    b.next_of("FRIEND_UPDATE").await;

    // A bia fecha a única conexão: só a ana, amiga dela, fica sabendo.
    drop(b);
    let event = a.next_of("FRIEND_PRESENCE").await;
    assert_eq!(event["d"], json!({"user_id": bia.id, "status": "offline"}));
    let mut b = Client::connect(&server, &bia).await;
    let event = a.next_of("FRIEND_PRESENCE").await;
    assert_eq!(event["d"]["status"], "online");
    c.assert_silent().await;
    b.assert_silent().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn dm_messages_and_typing_reach_only_the_two(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia, caio) =
        (user(&server, "ana").await, user(&server, "bia").await, user(&server, "caio").await);
    // O caio divide um servidor com a ana, mas não está na conversa.
    let (guild, _) = guild_with_two_members(&server, &ana, &caio).await;
    rest(&server, &ana, "POST", "/friends/requests", Some(json!({"username": "bia"}))).await;
    rest(&server, &bia, "POST", &format!("/friends/requests/{}/accept", ana.id), None).await;
    let dm = rest(&server, &ana, "POST", "/dms", Some(json!({"user_id": bia.id}))).await;
    let channel = dm["channel_id"].as_str().unwrap().to_owned();
    let mut a = Client::connect(&server, &ana).await;
    let mut b = Client::connect(&server, &bia).await;
    let mut c = Client::connect(&server, &caio).await;
    a.subscribe(&guild).await;
    c.subscribe(&guild).await;

    b.send(json!({"t": "TYPING_START", "d": {"channel_id": channel}})).await;
    let typing = a.next_of("DM_TYPING").await;
    assert_eq!(typing["d"], json!({"channel_id": channel, "user_id": bia.id}));

    let uri = format!("/channels/{channel}/messages");
    rest(&server, &bia, "POST", &uri, Some(json!({"content": "segredo"}))).await;
    assert_eq!(a.next_of("MESSAGE_CREATE").await["d"]["content"], "segredo");
    assert_eq!(b.next_of("MESSAGE_CREATE").await["d"]["content"], "segredo");
    c.assert_silent().await;

    // Desfeita a amizade, o "digitando" não chega mais.
    rest(&server, &bia, "DELETE", &format!("/friends/{}", ana.id), None).await;
    a.next_of("FRIEND_UPDATE").await;
    b.send(json!({"t": "TYPING_START", "d": {"channel_id": channel}})).await;
    a.assert_silent().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn reading_reaches_only_your_other_devices_and_only_when_it_advances(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia) = (user(&server, "ana").await, user(&server, "bia").await);
    rest(&server, &ana, "POST", "/friends/requests", Some(json!({"username": "bia"}))).await;
    rest(&server, &bia, "POST", &format!("/friends/requests/{}/accept", ana.id), None).await;
    let dm = rest(&server, &ana, "POST", "/dms", Some(json!({"user_id": bia.id}))).await;
    let channel = dm["channel_id"].as_str().unwrap().to_owned();
    let uri = format!("/channels/{channel}/messages");
    let message = rest(&server, &bia, "POST", &uri, Some(json!({"content": "oi"}))).await;
    let mut pc = Client::connect(&server, &ana).await;
    let mut phone = Client::connect(&server, &ana).await;
    let mut other = Client::connect(&server, &bia).await;

    let read = format!("/channels/{channel}/read");
    let body = json!({"message_id": message["id"]});
    rest(&server, &ana, "PUT", &read, Some(body.clone())).await;
    let expected = json!({"channel_id": channel, "message_id": message["id"]});
    assert_eq!(pc.next_of("READ_UPDATE").await["d"], expected);
    assert_eq!(phone.next_of("READ_UPDATE").await["d"], expected);
    rest(&server, &ana, "PUT", &read, Some(body)).await;
    phone.assert_silent().await;
    other.assert_silent().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn hello_tells_only_the_admin_that_it_is_the_admin(db: PgPool) {
    let mut state = state(db);
    state.admin_logins = vec!["login_ana".into()];
    let server = serve_app(router(state)).await;
    for (name, admin) in [("ana", Value::from(true)), ("bia", Value::Null)] {
        let u = user(&server, name).await;
        let ticket = ticket(&server, &u).await;
        let mut socket = open(&server, &ticket).await.unwrap();
        let text = socket.next().await.unwrap().unwrap().into_text().unwrap();
        let hello: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(hello["t"], "HELLO");
        assert_eq!(hello["d"]["admin"], admin, "{name}");
    }
}

/// Entra de novo na conta de `name`, como outro aparelho. Devolve também o cookie de refresh.
async fn login(server: &Server, name: &str) -> (User, String) {
    let body = json!({"login": format!("login_{name}"), "password": "senha-forte-1"});
    let r = call(&server.app, "POST", "/auth/login", Some(body), None, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let user = User {
        token: r.body["access_token"].as_str().unwrap().to_owned(),
        id: r.body["user"]["id"].as_str().unwrap().to_owned(),
    };
    (user, r.refresh_cookie.unwrap())
}

#[sqlx::test(migrations = "../migrations")]
async fn logout_closes_that_session_and_not_the_other_devices(db: PgPool) {
    let server = serve(db).await;
    let ana = user(&server, "ana").await;
    let (pc, cookie) = login(&server, "ana").await;
    let mut phone_ws = Client::connect(&server, &ana).await;
    let mut pc_ws = Client::connect(&server, &pc).await;
    let unused = ticket(&server, &pc).await;

    let r = call(&server.app, "POST", "/auth/logout", None, None, Some(&cookie)).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    pc_ws.assert_closed().await;

    // Nem um ticket novo, nem o que já estava na mão, abrem a conexão de novo.
    let r = call(&server.app, "POST", "/ws/ticket", None, Some(&pc.token), None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let socket = open(&server, &unused).await.unwrap();
    Client { socket }.assert_closed().await;

    phone_ws.send(json!({"t": "HEARTBEAT"})).await;
    phone_ws.next_of("HEARTBEAT_ACK").await;
}

#[sqlx::test(migrations = "../migrations")]
async fn a_stolen_refresh_token_closes_the_session(db: PgPool) {
    let server = serve(db.clone()).await;
    user(&server, "ana").await;
    let (pc, first) = login(&server, "ana").await;
    let mut ws = Client::connect(&server, &pc).await;
    let refresh = async |cookie: &str| {
        call(&server.app, "POST", "/auth/refresh", None, None, Some(cookie)).await
    };
    let second = refresh(&first).await.refresh_cookie.unwrap();
    assert_eq!(refresh(&second).await.status, StatusCode::OK);
    ws.send(json!({"t": "HEARTBEAT"})).await;
    ws.next_of("HEARTBEAT_ACK").await;

    // Passada a tolerância, o token antigo reaparece.
    sqlx::query("UPDATE refresh_tokens SET used_at = used_at - interval '1 hour'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(refresh(&first).await.status, StatusCode::UNAUTHORIZED);
    ws.assert_closed().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn an_invisible_person_connects_and_leaves_unseen(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia) = (user(&server, "ana").await, user(&server, "bia").await);
    rest(&server, &ana, "POST", "/friends/requests", Some(json!({"username": "bia"}))).await;
    let accept = format!("/friends/requests/{}/accept", ana.id);
    rest(&server, &bia, "POST", &accept, None).await;
    let guild = rest(&server, &ana, "POST", "/guilds", Some(json!({"name": "A"}))).await;
    let invite = invite_path(&server.app, &ana.token, &guild).await;
    rest(&server, &bia, "POST", &invite, None).await;
    let subscribe = json!({"t": "SUBSCRIBE", "d": {"guild_id": guild["id"]}});
    let mut hers = Client::connect(&server, &bia).await;
    hers.send(subscribe.clone()).await;
    assert_eq!(hers.next().await["t"], "SUBSCRIBED");

    let status = |status: &str| Some(json!({"status": status}));
    rest(&server, &ana, "PUT", "/users/@me/status", status("invisible")).await;
    let mut mine = Client::connect(&server, &ana).await;
    mine.send(subscribe.clone()).await;
    let online = mine.next().await["d"]["online"].clone();
    assert_eq!(online.as_array().unwrap().len(), 2, "ela se vê, e vê a amiga");
    mine.socket.close(None).await.unwrap();
    hers.assert_silent().await;

    // Ausente, ela volta a aparecer, e a saída também.
    rest(&server, &ana, "PUT", "/users/@me/status", status("away")).await;
    assert_eq!(hers.next().await["t"], "USER_UPDATE");
    let mut mine = Client::connect(&server, &ana).await;
    let seen = hers.next().await;
    assert_eq!((&seen["t"], &seen["d"]["status"]), (&json!("FRIEND_PRESENCE"), &json!("online")));
    mine.socket.close(None).await.unwrap();
    assert_eq!(hers.next().await["d"]["status"], "offline");
}
