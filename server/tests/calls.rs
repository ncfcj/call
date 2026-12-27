//! Testes de integração da chamada privada: as rotas `/dms/{id}/call`, o token da sala e os
//! eventos do WebSocket. Um servidor de verdade numa porta livre e clients WS reais.

mod common;

use std::{net::SocketAddr, sync::Arc, time::Duration};

use axum::{Router, http::StatusCode};
use call_server::calls::Calls;
use common::{FakeRooms, Reply, call, notice, register, router, send_notice, state_with_rooms};
use futures_util::StreamExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

const WAIT: Duration = Duration::from_secs(3);
const SILENCE: Duration = Duration::from_millis(300);
/// Tempo limite curto, para o teste do `missed` não esperar 30 s.
const RING_TIMEOUT: Duration = Duration::from_millis(500);

struct Server {
    app: Router,
    addr: SocketAddr,
    rooms: Arc<FakeRooms>,
}

async fn serve(db: PgPool) -> Server {
    let (mut state, rooms) = state_with_rooms(db);
    state.calls = Arc::new(Calls::new(RING_TIMEOUT));
    let app = router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app.clone()).into_future());
    Server { app, addr, rooms }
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

async fn send(server: &Server, u: &User, uri: &str, body: Option<Value>) -> Reply {
    call(&server.app, "POST", uri, body, Some(&u.token), None).await
}

async fn post(server: &Server, u: &User, uri: &str) -> StatusCode {
    call(&server.app, "POST", uri, None, Some(&u.token), None).await.status
}

/// Amigos com uma conversa aberta: devolve o id da conversa.
async fn friends_with_dm(server: &Server, a: &User, b: &User, b_name: &str) -> String {
    let r = send(server, a, "/friends/requests", Some(json!({"username": b_name}))).await;
    assert_eq!(r.status, StatusCode::CREATED);
    let r = send(server, b, &format!("/friends/requests/{}/accept", a.id), None).await;
    assert_eq!(r.status, StatusCode::OK);
    let r = send(server, a, "/dms", Some(json!({"user_id": b.id}))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.body["channel_id"].as_str().unwrap().to_owned()
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Client {
    socket: Socket,
}

impl Client {
    async fn connect(server: &Server, u: &User) -> Self {
        let r = send(server, u, "/ws/ticket", None).await;
        let ticket = r.body["ticket"].as_str().unwrap();
        let url = format!("ws://{}/ws?ticket={ticket}", server.addr);
        let (socket, _) = connect_async(url).await.unwrap();
        let mut client = Self { socket };
        assert_eq!(client.next().await["t"], "HELLO");
        client
    }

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

    /// Próximo evento de chamada, pulando presença e amizade.
    async fn next_call(&mut self) -> Value {
        loop {
            let event = self.next().await;
            if event["t"].as_str().unwrap().starts_with("CALL_") {
                return event;
            }
        }
    }

    /// Próximo evento `t`, pulando os outros.
    async fn next_of(&mut self, t: &str) -> Value {
        loop {
            let event = self.next().await;
            if event["t"] == t {
                return event;
            }
        }
    }

    /// Nenhum evento de chamada chega num intervalo curto.
    async fn assert_no_call(&mut self) {
        while let Ok(Some(Ok(Message::Text(text)))) =
            tokio::time::timeout(SILENCE, self.socket.next()).await
        {
            assert!(
                !text.contains("\"CALL_") && !text.contains("VOICE_STATE"),
                "inesperado: {text}"
            );
        }
    }
}

fn ended(channel: &str, reason: &str) -> Value {
    json!({"t": "CALL_ENDED", "d": {"channel_id": channel, "reason": reason}})
}

#[sqlx::test(migrations = "../migrations")]
async fn ring_accept_and_both_get_the_room_token(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia, teo) =
        (user(&server, "ana").await, user(&server, "bia").await, user(&server, "teo").await);
    let dm = friends_with_dm(&server, &ana, &bia, "bia").await;
    let (mut a, mut b, mut t) = (
        Client::connect(&server, &ana).await,
        Client::connect(&server, &bia).await,
        Client::connect(&server, &teo).await,
    );
    let token = format!("/channels/{dm}/voice/nexus-token");

    assert_eq!(post(&server, &ana, &format!("/dms/{dm}/call")).await, StatusCode::NO_CONTENT);
    for c in [&mut a, &mut b] {
        let ring = c.next_call().await;
        assert_eq!(ring["t"], "CALL_RING");
        assert_eq!(ring["d"]["channel_id"], dm.as_str());
        assert_eq!(ring["d"]["caller"]["id"], ana.id.as_str());
    }
    assert_eq!(post(&server, &ana, &token).await, StatusCode::FORBIDDEN, "ainda tocando");
    assert_eq!(post(&server, &ana, &format!("/dms/{dm}/call/accept")).await, StatusCode::CONFLICT);

    assert_eq!(
        post(&server, &bia, &format!("/dms/{dm}/call/accept")).await,
        StatusCode::NO_CONTENT
    );
    let accepted = json!({"t": "CALL_ACCEPTED", "d": {"channel_id": dm}});
    assert_eq!(a.next_call().await, accepted);
    assert_eq!(b.next_call().await, accepted);
    for u in [&ana, &bia] {
        let r = send(&server, u, &token, None).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.body);
        assert!(r.body["token"].as_str().is_some_and(|t| !t.is_empty()));
    }
    assert_eq!(post(&server, &teo, &token).await, StatusCode::NOT_FOUND);
    t.assert_no_call().await;

    // Desligar a atendida avisa os dois e tira os dois da sala.
    assert_eq!(post(&server, &bia, &format!("/dms/{dm}/call/end")).await, StatusCode::NO_CONTENT);
    assert_eq!(a.next_call().await, ended(&dm, "hung_up"));
    assert_eq!(b.next_call().await, ended(&dm, "hung_up"));
    // O registro na conversa é gravado numa tarefa à parte: esperar o MESSAGE_CREATE dele, e não
    // um tempo fixo, que não basta num runner da CI carregado.
    for c in [&mut a, &mut b] {
        assert_eq!(c.next_of("MESSAGE_CREATE").await["d"]["kind"], "call_ended");
    }
    let mut removed = server.rooms.removed();
    removed.sort();
    let mut want = vec![(dm.clone(), ana.id.clone()), (dm.clone(), bia.id.clone())];
    want.sort();
    assert_eq!(removed, want);
    assert_eq!(post(&server, &ana, &token).await, StatusCode::FORBIDDEN, "acabou");
    let r =
        call(&server.app, "GET", &format!("/channels/{dm}/messages"), None, Some(&ana.token), None)
            .await;
    let kinds: Vec<_> = r.body.as_array().unwrap().iter().map(|m| m["kind"].clone()).collect();
    assert_eq!(kinds, [json!("call_ended")], "a atendida fica como finalizada, não perdida");
}

/// O app já sai da sala em que estava, mas só naquele em que a pessoa atendeu: outra janela ou
/// outro aparelho dela seguiria na sala, e ela ficaria nas duas chamadas.
#[sqlx::test(migrations = "../migrations")]
async fn answering_leaves_the_other_rooms(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia, teo) =
        (user(&server, "ana").await, user(&server, "bia").await, user(&server, "teo").await);
    let dm = friends_with_dm(&server, &ana, &bia, "bia").await;
    let r = send(&server, &ana, "/guilds", Some(json!({"name": "Turma"}))).await;
    let guild = r.body;
    let uri = format!("/guilds/{}/channels", guild["id"].as_str().unwrap());
    let r = call(&server.app, "GET", &uri, None, Some(&ana.token), None).await;
    let channels = r.body.as_array().unwrap();
    let voice = channels.iter().find(|c| c["kind"] == "voice").unwrap()["id"].as_str().unwrap();
    // A Bia e o Teo entram como membros, para ninguém sair da sala por outro motivo.
    for u in [&bia, &teo] {
        let uri = common::invite_path(&server.app, &ana.token, &guild).await;
        assert_eq!(send(&server, u, &uri, None).await.status, StatusCode::OK);
    }
    for (u, participante) in [(&ana, 1), (&bia, 2), (&teo, 3)] {
        let body = notice("entrou", voice, &u.id, participante);
        assert_eq!(send_notice(&server.app, &body).await, StatusCode::OK);
    }

    post(&server, &ana, &format!("/dms/{dm}/call")).await;
    assert!(server.rooms.removed().is_empty(), "enquanto toca, cada um segue onde está");
    assert_eq!(
        post(&server, &bia, &format!("/dms/{dm}/call/accept")).await,
        StatusCode::NO_CONTENT
    );
    let mut removed = server.rooms.removed();
    removed.sort();
    let mut want = vec![(voice.to_owned(), ana.id.clone()), (voice.to_owned(), bia.id.clone())];
    want.sort();
    assert_eq!(removed, want, "quem ligou e quem atendeu saem da sala; o Teo fica");
}

#[sqlx::test(migrations = "../migrations")]
async fn a_third_party_gets_404_and_an_ex_friend_403(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia, teo) =
        (user(&server, "ana").await, user(&server, "bia").await, user(&server, "teo").await);
    let dm = friends_with_dm(&server, &ana, &bia, "bia").await;
    for action in ["call", "call/accept", "call/decline", "call/end"] {
        let uri = format!("/dms/{dm}/{action}");
        assert_eq!(post(&server, &teo, &uri).await, StatusCode::NOT_FOUND, "{action}");
    }

    // Desfazer a amizade encerra a chamada em andamento.
    let (mut a, mut b) =
        (Client::connect(&server, &ana).await, Client::connect(&server, &bia).await);
    post(&server, &ana, &format!("/dms/{dm}/call")).await;
    a.next_call().await;
    b.next_call().await;
    let r =
        call(&server.app, "DELETE", &format!("/friends/{}", ana.id), None, Some(&bia.token), None)
            .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert_eq!(a.next_call().await, ended(&dm, "hung_up"));
    assert_eq!(b.next_call().await, ended(&dm, "hung_up"));
    assert_eq!(post(&server, &ana, &format!("/dms/{dm}/call")).await, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../migrations")]
async fn decline_and_cancel_end_it_for_both(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia) = (user(&server, "ana").await, user(&server, "bia").await);
    let dm = friends_with_dm(&server, &ana, &bia, "bia").await;
    let (mut a, mut b) =
        (Client::connect(&server, &ana).await, Client::connect(&server, &bia).await);
    let place = format!("/dms/{dm}/call");

    post(&server, &ana, &place).await;
    a.next_call().await;
    b.next_call().await;
    assert_eq!(post(&server, &ana, &format!("/dms/{dm}/call/decline")).await, StatusCode::CONFLICT);
    assert_eq!(
        post(&server, &bia, &format!("/dms/{dm}/call/decline")).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(a.next_call().await, ended(&dm, "declined"));
    assert_eq!(b.next_call().await, ended(&dm, "declined"));
    assert_eq!(b.next_of("MESSAGE_CREATE").await["d"]["kind"], "call_missed", "recusada");

    post(&server, &ana, &place).await;
    a.next_call().await;
    b.next_call().await;
    assert_eq!(post(&server, &ana, &format!("/dms/{dm}/call/end")).await, StatusCode::NO_CONTENT);
    assert_eq!(a.next_call().await, ended(&dm, "cancelled"));
    assert_eq!(b.next_call().await, ended(&dm, "cancelled"));
    assert_eq!(post(&server, &ana, &format!("/dms/{dm}/call/end")).await, StatusCode::NOT_FOUND);
    assert!(server.rooms.removed().is_empty(), "ninguém entrou na sala");
}

#[sqlx::test(migrations = "../migrations")]
async fn cross_calls_become_one_accepted_call(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia) = (user(&server, "ana").await, user(&server, "bia").await);
    let dm = friends_with_dm(&server, &ana, &bia, "bia").await;
    let (mut a, mut b) =
        (Client::connect(&server, &ana).await, Client::connect(&server, &bia).await);
    let place = format!("/dms/{dm}/call");

    assert_eq!(post(&server, &ana, &place).await, StatusCode::NO_CONTENT);
    assert_eq!(post(&server, &bia, &place).await, StatusCode::NO_CONTENT);
    for c in [&mut a, &mut b] {
        assert_eq!(c.next_call().await["t"], "CALL_RING");
        assert_eq!(c.next_call().await["t"], "CALL_ACCEPTED");
    }
    let r = send(&server, &bia, &format!("/channels/{dm}/voice/nexus-token"), None).await;
    assert_eq!(r.status, StatusCode::OK);
    // Atendida antes do tempo limite: não acaba como missed.
    tokio::time::sleep(RING_TIMEOUT).await;
    a.assert_no_call().await;
}

#[sqlx::test(migrations = "../migrations")]
async fn unanswered_ends_as_missed(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia) = (user(&server, "ana").await, user(&server, "bia").await);
    let dm = friends_with_dm(&server, &ana, &bia, "bia").await;
    let (mut a, mut b) =
        (Client::connect(&server, &ana).await, Client::connect(&server, &bia).await);

    post(&server, &ana, &format!("/dms/{dm}/call")).await;
    a.next_call().await;
    b.next_call().await;
    assert_eq!(a.next_call().await, ended(&dm, "missed"));
    assert_eq!(b.next_call().await, ended(&dm, "missed"));
    assert_eq!(post(&server, &bia, &format!("/dms/{dm}/call/accept")).await, StatusCode::NOT_FOUND);

    // A chamada perdida fica na conversa, com quem ligou como autor, e chega aos dois.
    for c in [&mut a, &mut b] {
        let m = c.next_of("MESSAGE_CREATE").await;
        assert_eq!(m["d"]["kind"], "call_missed");
        assert_eq!(m["d"]["author"]["id"], ana.id.as_str());
        assert!(m["d"]["content"].as_str().unwrap().starts_with("Chamada perdida de "));
    }
    let r =
        call(&server.app, "GET", &format!("/channels/{dm}/messages"), None, Some(&bia.token), None)
            .await;
    assert_eq!(r.body.as_array().unwrap().len(), 1);
    assert_eq!(r.body[0]["kind"], "call_missed");
}

#[sqlx::test(migrations = "../migrations")]
async fn connecting_while_it_rings_gets_the_ring(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia) = (user(&server, "ana").await, user(&server, "bia").await);
    let dm = friends_with_dm(&server, &ana, &bia, "bia").await;

    // A bia está offline quando a ana liga.
    assert_eq!(post(&server, &ana, &format!("/dms/{dm}/call")).await, StatusCode::NO_CONTENT);
    let mut b = Client::connect(&server, &bia).await;
    let ring = b.next().await;
    assert_eq!(ring["t"], "CALL_RING", "logo depois do HELLO");
    assert_eq!(ring["d"]["caller"]["id"], ana.id.as_str());
    let mut a = Client::connect(&server, &ana).await;
    a.assert_no_call().await;
    // A conexão segue viva depois do toque pendente.
    assert_eq!(
        post(&server, &bia, &format!("/dms/{dm}/call/accept")).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(b.next_call().await["t"], "CALL_ACCEPTED");
}

/// Um aviso do Nexus, assinado como ele manda.
async fn nexus(server: &Server, body: &Value) {
    assert_eq!(send_notice(&server.app, body).await, StatusCode::OK);
}

#[sqlx::test(migrations = "../migrations")]
async fn the_room_emptying_ends_the_call_without_voice_states(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia) = (user(&server, "ana").await, user(&server, "bia").await);
    let dm = friends_with_dm(&server, &ana, &bia, "bia").await;
    let (mut a, mut b) =
        (Client::connect(&server, &ana).await, Client::connect(&server, &bia).await);
    post(&server, &ana, &format!("/dms/{dm}/call")).await;
    post(&server, &bia, &format!("/dms/{dm}/call/accept")).await;
    for c in [&mut a, &mut b] {
        c.next_call().await;
        c.next_call().await;
    }

    nexus(&server, &notice("entrou", &dm, &ana.id, 1)).await;
    nexus(&server, &notice("entrou", &dm, &bia.id, 2)).await;
    // Uma conexão antiga da ana saindo não conta, nem a bia saindo com a ana ainda lá.
    nexus(&server, &notice("saiu", &dm, &ana.id, 9)).await;
    nexus(&server, &notice("saiu", &dm, &bia.id, 2)).await;
    a.assert_no_call().await;

    nexus(&server, &notice("saiu", &dm, &ana.id, 1)).await;
    assert_eq!(a.next_call().await, ended(&dm, "hung_up"));
    assert_eq!(b.next_call().await, ended(&dm, "hung_up"));
}

/// Quem cai e volta logo (a internet piscou) não acaba com a chamada: a sala vazia espera um
/// pouco antes.
#[sqlx::test(migrations = "../migrations")]
async fn the_room_emptying_for_a_moment_keeps_the_call(db: PgPool) {
    let (mut state, rooms) = state_with_rooms(db);
    state.empty_room_grace = Duration::from_millis(400);
    let app = router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(axum::serve(listener, app.clone()).into_future());
    let server = Server { app, addr, rooms };
    let (ana, bia) = (user(&server, "ana").await, user(&server, "bia").await);
    let dm = friends_with_dm(&server, &ana, &bia, "bia").await;
    let mut a = Client::connect(&server, &ana).await;
    post(&server, &ana, &format!("/dms/{dm}/call")).await;
    post(&server, &bia, &format!("/dms/{dm}/call/accept")).await;
    a.next_call().await;
    a.next_call().await;

    nexus(&server, &notice("entrou", &dm, &ana.id, 1)).await;
    nexus(&server, &notice("saiu", &dm, &ana.id, 1)).await;
    nexus(&server, &notice("entrou", &dm, &ana.id, 2)).await;
    tokio::time::sleep(Duration::from_millis(600)).await;
    a.assert_no_call().await;
    let r = send(&server, &bia, &format!("/channels/{dm}/voice/nexus-token"), None).await;
    assert_eq!(r.status, StatusCode::OK, "a chamada continua");
}

/// Uma saída de uma conexão que a sala não conhece (aviso atrasado, de antes da chamada) não
/// acaba com a chamada, mesmo com a sala vazia.
#[sqlx::test(migrations = "../migrations")]
async fn a_stale_leave_keeps_the_call(db: PgPool) {
    let server = serve(db).await;
    let (ana, bia) = (user(&server, "ana").await, user(&server, "bia").await);
    let dm = friends_with_dm(&server, &ana, &bia, "bia").await;
    let mut a = Client::connect(&server, &ana).await;
    post(&server, &ana, &format!("/dms/{dm}/call")).await;
    post(&server, &bia, &format!("/dms/{dm}/call/accept")).await;
    a.next_call().await;
    a.next_call().await;

    nexus(&server, &notice("saiu", &dm, &ana.id, 9)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    a.assert_no_call().await;
    let r = send(&server, &bia, &format!("/channels/{dm}/voice/nexus-token"), None).await;
    assert_eq!(r.status, StatusCode::OK, "a chamada continua");
}
