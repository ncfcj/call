//! Limite de requisições, de tamanho do corpo, e formato dos erros que vêm do próprio axum.

mod common;

use std::time::Duration;

use axum::{
    Router,
    body::Body,
    http::{Request, Response, StatusCode, header},
};
use call_server::config::Caps;
use common::{app, call, invite_path, register, router, state};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio_tungstenite::tungstenite::{self, client::IntoClientRequest};
use tower::ServiceExt;

async fn raw(app: &Router, method: &str, uri: &str, ip: &str, body: String) -> Response<Body> {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("X-Forwarded-For", ip)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body))
        .unwrap();
    app.clone().oneshot(req).await.unwrap()
}

async fn json_of(res: Response<Body>) -> Value {
    assert_eq!(res.headers()[header::CONTENT_TYPE], "application/json");
    serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap()
}

async fn token(app: &Router, name: &str) -> String {
    register(app, name).await.body["access_token"].as_str().unwrap().to_owned()
}

#[sqlx::test(migrations = "../migrations")]
async fn public_routes_are_limited_per_ip(db: PgPool) {
    let app = app(db);
    // O login gasta Argon2 (mais de 6 s no total reporiam o saldo), por isso fica com a folga.
    // O quarto campo é o corpo do pedido de outro IP: igual, menos no login, que tem também um
    // limite por conta — de outro IP, só não é afetado quem usa outra conta.
    let cases = [
        ("/auth/register", 10, json!({"username": "", "display_name": "", "password": ""}), None),
        ("/auth/refresh", 30, Value::Null, None),
        (
            "/auth/login",
            10,
            json!({"login": "ninguem", "password": "x"}),
            Some(json!({"login": "outra-conta", "password": "x"})),
        ),
    ];
    for (uri, burst, body, other_body) in cases {
        let mut seen = Vec::new();
        // Sobra de 5: o saldo pode repor alguma enquanto o teste roda.
        for _ in 0..burst + 5 {
            seen.push(raw(&app, "POST", uri, "203.0.113.1", body.to_string()).await);
        }
        assert!(
            seen[..burst].iter().all(|r| r.status() != StatusCode::TOO_MANY_REQUESTS),
            "{uri}: o burst passa"
        );
        let refused = seen.pop().unwrap();
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS, "{uri}");
        let wait: u64 = refused.headers()[header::RETRY_AFTER].to_str().unwrap().parse().unwrap();
        assert!((1..=30).contains(&wait), "{uri}: {wait}");
        assert_eq!(json_of(refused).await["code"], "rate_limited");

        let other_body = other_body.unwrap_or(body);
        let other = raw(&app, "POST", uri, "203.0.113.2", other_body.to_string()).await;
        assert_ne!(other.status(), StatusCode::TOO_MANY_REQUESTS, "{uri}: outro IP não é afetado");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn logged_in_routes_are_limited_per_user(db: PgPool) {
    let app = app(db);
    let ana = token(&app, "ana").await;
    let bia = token(&app, "bia").await;
    let missing = "/channels/00000000-0000-0000-0000-000000000000";
    let cases = [
        ("/ws/ticket".to_owned(), 30, None),
        (format!("{missing}/messages"), 10, Some(json!({"content": "oi"}))),
        (format!("{missing}/voice/nexus-token"), 10, None),
    ];
    for (uri, burst, body) in cases {
        let mut last = StatusCode::OK;
        for i in 0..burst + 5 {
            last = call(&app, "POST", &uri, body.clone(), Some(&ana), None).await.status;
            assert!(i >= burst || last != StatusCode::TOO_MANY_REQUESTS, "{uri}: o burst passa");
        }
        assert_eq!(last, StatusCode::TOO_MANY_REQUESTS, "{uri}");
        let other = call(&app, "POST", &uri, body, Some(&bia), None).await;
        assert_ne!(other.status, StatusCode::TOO_MANY_REQUESTS, "{uri}: outra pessoa passa");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn creating_guilds_channels_and_invites_is_limited_per_user(db: PgPool) {
    // Sem os tetos de quantidade no caminho, só o de velocidade.
    let mut state = state(db);
    state.caps = Caps { guilds_per_owner: 100, channels_per_kind: 100, ..Caps::default() };
    let app = router(state);
    let ana = token(&app, "ana").await;
    let bia = token(&app, "bia").await;
    let create = async |uri: &str, body: &Value, who: &str| {
        call(&app, "POST", uri, Some(body.clone()), Some(who), None).await
    };

    let guild = json!({"name": "Amigos"});
    let mut last = String::new();
    for _ in 0..10 {
        let r = create("/guilds", &guild, &ana).await;
        assert_eq!(r.status, StatusCode::CREATED);
        last = r.body["id"].as_str().unwrap().to_owned();
    }
    assert_eq!(create("/guilds", &guild, &ana).await.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(create("/guilds", &guild, &bia).await.status, StatusCode::CREATED, "outra pessoa");

    let cases = [
        ("channels", 30, json!({"name": "geral", "kind": "text"})),
        ("invites", 10, json!({"expires_in": "1h"})),
    ];
    for (what, burst, body) in cases {
        let uri = format!("/guilds/{last}/{what}");
        for _ in 0..burst {
            assert_eq!(create(&uri, &body, &ana).await.status, StatusCode::CREATED, "{what}");
        }
        let refused = create(&uri, &body, &ana).await;
        assert_eq!(refused.status, StatusCode::TOO_MANY_REQUESTS, "{what}");
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn framework_errors_use_the_api_format(db: PgPool) {
    let app = app(db);
    let token = token(&app, "ana").await;
    let big = json!({"username": "ana", "password": "x".repeat(64 * 1024)}).to_string();
    let cases = [
        ("POST", "/auth/login", "{", 400, "validation", "requisição inválida"),
        ("POST", "/auth/login", "{}", 422, "validation", "requisição inválida"),
        ("GET", "/auth/login", "", 405, "validation", "requisição inválida"),
        ("GET", "/nada", "", 404, "not_found", "não encontrado"),
        ("POST", "/auth/login", &big, 413, "validation", "requisição grande demais"),
    ];
    for (method, uri, body, status, code, message) in cases {
        let res = raw(&app, method, uri, "203.0.113.1", body.to_owned()).await;
        assert_eq!(res.status(), status, "{method} {uri}");
        assert_eq!(json_of(res).await, json!({"code": code, "message": message}));
    }
    // Na URL e na query (o `call` falha se o corpo não for JSON).
    for uri in [
        "/guilds/nao-e-uuid",
        "/channels/00000000-0000-0000-0000-000000000000/messages?limit=muitas",
    ] {
        let r = call(&app, "GET", uri, None, Some(&token), None).await;
        assert_eq!((r.status, &r.body["code"]), (StatusCode::BAD_REQUEST, &json!("validation")));
    }
}

#[sqlx::test(migrations = "../migrations")]
async fn longest_message_fits_the_body_limit(db: PgPool) {
    let app = app(db);
    let token = token(&app, "ana").await;
    let guild =
        call(&app, "POST", "/guilds", Some(json!({"name": "G1"})), Some(&token), None).await;
    let uri = format!("/guilds/{}/channels", guild.body["id"].as_str().unwrap());
    let channels = call(&app, "GET", &uri, None, Some(&token), None).await;
    let text = channels.body.as_array().unwrap().iter().find(|c| c["kind"] == "text").unwrap();
    let escaped = format!(r#"{{"content":"{}"}}"#, r"😀".repeat(4000));
    let req = Request::post(format!("/channels/{}/messages", text["id"].as_str().unwrap()))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(escaped))
        .unwrap();
    assert_eq!(app.oneshot(req).await.unwrap().status(), StatusCode::CREATED);
}

#[sqlx::test(migrations = "../migrations")]
async fn nexus_signaling_is_limited_per_ip(db: PgPool) {
    // Ninguém escuta na porta 9: cada tentativa que passa do limite responde 503.
    let nexus = call_server::nexus::Nexus::new(common::NEXUS_URL, common::NEXUS_SEGREDO.as_bytes())
        .com_interno("ws://127.0.0.1:9/rtc");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = common::router(common::state_with_nexus(db, Some(nexus)));
    tokio::spawn(axum::serve(listener, app).into_future());
    let connect = async |ip: &str| {
        let mut req = format!("ws://{addr}/nexus/rtc").into_client_request().unwrap();
        req.headers_mut().insert("X-Forwarded-For", ip.parse().unwrap());
        match tokio_tungstenite::connect_async(req).await {
            Err(tungstenite::Error::Http(res)) => res.status(),
            other => panic!("{other:?}"),
        }
    };

    for _ in 0..60 {
        assert_eq!(connect("203.0.113.1").await, StatusCode::SERVICE_UNAVAILABLE);
    }
    let mut last = StatusCode::OK;
    // Sobra de 5: o saldo pode repor alguma enquanto o teste roda.
    for _ in 0..5 {
        last = connect("203.0.113.1").await;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(connect("203.0.113.2").await, StatusCode::SERVICE_UNAVAILABLE);
}

/// Tentativa de senha na mesma conta é limitada mesmo trocando de IP (palpite distribuído).
#[sqlx::test(migrations = "../migrations")]
async fn login_is_limited_per_account_across_ips(db: PgPool) {
    let app = app(db);
    register(&app, "zoe").await; // login = login_zoe, senha = senha-forte-1
    let errada = json!({"login": "login_zoe", "password": "errada"}).to_string();
    // Dez tentativas, cada uma de um IP diferente: o limite por IP nunca dispara.
    for n in 1..=10 {
        let r = raw(&app, "POST", "/auth/login", &format!("10.0.0.{n}"), errada.clone()).await;
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED, "tentativa {n}");
    }
    // A 11ª, de mais um IP novo, bate no limite da conta.
    let r = raw(&app, "POST", "/auth/login", "10.0.0.11", errada).await;
    assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS, "o limite por conta segurou");
}

/// Acertar a senha zera o limite da conta: errar antes não tranca quem sabe a senha.
#[sqlx::test(migrations = "../migrations")]
async fn a_correct_login_clears_the_account_limit(db: PgPool) {
    let app = app(db);
    register(&app, "ivo").await;
    let errada = json!({"login": "login_ivo", "password": "errada"}).to_string();
    let certa = json!({"login": "login_ivo", "password": "senha-forte-1"}).to_string();
    // Nove erros (restaria um do burst de dez), cada um de um IP diferente.
    for n in 1..=9 {
        let r = raw(&app, "POST", "/auth/login", &format!("10.1.0.{n}"), errada.clone()).await;
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED, "erro {n}");
    }
    // O acerto passa e zera o saldo da conta.
    let r = raw(&app, "POST", "/auth/login", "10.1.0.50", certa).await;
    assert_eq!(r.status(), StatusCode::OK, "o acerto passa");
    // Com o saldo zerado, erra de novo e ainda recebe 401, não 429: o burst voltou.
    let r = raw(&app, "POST", "/auth/login", "10.1.0.51", errada).await;
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED, "o acerto limpou o limite da conta");
}

/// Os tetos padrão: 2 servidores por dono e, em cada um, 2 canais de texto e 2 de voz.
#[sqlx::test(migrations = "../migrations")]
async fn each_owner_has_a_cap_of_guilds_and_channels(db: PgPool) {
    let app = app(db.clone());
    let ana = token(&app, "ana").await;
    let bia = token(&app, "bia").await;
    let send = async |method: &str, uri: &str, body: Value, who: &str| {
        call(&app, method, uri, Some(body), Some(who), None).await
    };
    let guild = json!({"name": "Amigos"});

    let first = send("POST", "/guilds", guild.clone(), &ana).await.body;
    assert_eq!(send("POST", "/guilds", guild.clone(), &ana).await.status, StatusCode::CREATED);
    let refused = send("POST", "/guilds", guild.clone(), &ana).await;
    assert_eq!((refused.status, &refused.body["code"]), (StatusCode::CONFLICT, &json!("conflict")));
    assert_eq!(
        refused.body["message"],
        "você chegou ao limite de servidores por pessoa (2); apague um para criar outro"
    );

    // Participar não conta: a bia entra num servidor da ana e ainda cria os dois dela.
    let invite = invite_path(&app, &ana, &first).await;
    assert_eq!(send("POST", &invite, Value::Null, &bia).await.status, StatusCode::OK);
    for _ in 0..2 {
        assert_eq!(send("POST", "/guilds", guild.clone(), &bia).await.status, StatusCode::CREATED);
    }

    // Todo servidor nasce com um canal de cada tipo: cabe mais um de cada.
    let g = first["id"].as_str().unwrap();
    let channels = format!("/guilds/{g}/channels");
    for (kind, name) in [("text", "texto"), ("voice", "voz")] {
        let body = json!({"name": "novo", "kind": kind});
        let r = send("POST", &channels, body.clone(), &ana).await;
        assert_eq!(r.status, StatusCode::CREATED, "{kind}");
        let refused = send("POST", &channels, body.clone(), &ana).await;
        assert_eq!(refused.status, StatusCode::CONFLICT, "{kind}");
        assert_eq!(
            refused.body["message"],
            format!(
                "o servidor chegou ao limite de canais de {name} (2); apague um para criar outro"
            )
        );
        // Apagar um abre o lugar.
        let uri = format!("/channels/{}", r.body["id"].as_str().unwrap());
        assert_eq!(send("DELETE", &uri, Value::Null, &ana).await.status, StatusCode::NO_CONTENT);
        assert_eq!(send("POST", &channels, body, &ana).await.status, StatusCode::CREATED);
    }

    // Transferir não fura o teto de quem recebe, e a recusa não muda nada.
    let me = send("GET", "/users/@me", Value::Null, &bia).await.body;
    let owner = format!("/guilds/{g}/owner");
    let to_bia = json!({"user_id": me["id"]});
    let refused = send("PUT", &owner, to_bia.clone(), &ana).await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert_eq!(
        refused.body["message"],
        "essa pessoa chegou ao limite de servidores por pessoa (2)"
    );
    let still = send("GET", &format!("/guilds/{g}"), Value::Null, &ana).await.body;
    assert_eq!(still["owner_id"], first["owner_id"]);

    // Teto baixado: quem já passou dele fica com o que tem, e só não cria mais.
    let mut state = state(db);
    state.caps = Caps { guilds_per_owner: 1, channels_per_kind: 1, ..Caps::default() };
    let lower = router(state);
    let r = call(&lower, "POST", "/guilds", Some(guild), Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let mine = call(&lower, "GET", "/users/@me/guilds", None, Some(&ana), None).await.body;
    assert_eq!(mine.as_array().unwrap().len(), 2);
}

/// Outra criação no meio do caminho segura a contagem: o pedido espera ela terminar e a conta, em vez
/// de contar antes e passar do teto.
#[sqlx::test(migrations = "../migrations")]
async fn simultaneous_creations_do_not_pass_the_cap(db: PgPool) {
    let app = app(db.clone());
    let ana = token(&app, "ana").await;
    let guild = json!({"name": "Amigos"});
    let first = call(&app, "POST", "/guilds", Some(guild.clone()), Some(&ana), None).await.body;
    let (g, owner) = (first["id"].as_str().unwrap(), first["owner_id"].as_str().unwrap());

    // Cada caso ocupa o último lugar numa transação aberta, com a mesma trava da rota.
    let cases = [
        (
            "/guilds".to_owned(),
            guild,
            ("SELECT 1 FROM users WHERE id = $1::uuid FOR NO KEY UPDATE", owner),
            "INSERT INTO guilds (id, name, owner_id) VALUES (gen_random_uuid(), 'x', $1::uuid)",
        ),
        (
            format!("/guilds/{g}/channels"),
            json!({"name": "novo", "kind": "text"}),
            ("SELECT 1 FROM guilds WHERE id = $1::uuid FOR UPDATE", g),
            "INSERT INTO channels (id, guild_id, name, kind)
             VALUES (gen_random_uuid(), $1::uuid, 'x', 'text')",
        ),
    ];
    for (uri, body, (lock, id), insert) in cases {
        let mut tx = db.begin().await.unwrap();
        for sql in [lock, insert] {
            sqlx::query(sql).bind(id).execute(&mut *tx).await.unwrap();
        }
        let mut request = std::pin::pin!(call(&app, "POST", &uri, Some(body), Some(&ana), None));
        let early = tokio::time::timeout(Duration::from_millis(300), &mut request).await;
        assert!(early.is_err(), "{uri}: devia esperar a outra criação");
        tx.commit().await.unwrap();
        assert_eq!(request.await.status, StatusCode::CONFLICT, "{uri}");
    }
}
