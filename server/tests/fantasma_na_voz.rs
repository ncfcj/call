//! Regressão de segurança: ninguém continua numa sala de voz do Nexus depois de perder o acesso ao
//! servidor. Antes, quem saía pelo botão (e também em alguns casos de timeout/exclusão) ficava na
//! sala, ouvindo e falando, invisível na lista e sem ninguém poder removê-lo.

mod common;

use axum::{Router, http::StatusCode};
use common::{FakeRooms, call, invite_path, notice, register, send_notice};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;

struct Harness {
    app: Router,
    state: call_server::state::AppState,
    rooms: Arc<FakeRooms>,
}

fn harness(db: PgPool) -> Harness {
    // `state_with_rooms` já dá o Nexus de mentira (grava as remoções) e a sala sem tolerância.
    let (state, rooms) = common::state_with_rooms(db);
    Harness { app: common::router(state.clone()), state, rooms }
}

fn ids(reply: &common::Reply) -> (String, String) {
    (
        reply.body["access_token"].as_str().unwrap().to_owned(),
        reply.body["user"]["id"].as_str().unwrap().to_owned(),
    )
}

async fn voice_channel(app: &Router, token: &str, guild: &Value) -> String {
    let uri = format!("/guilds/{}/channels", guild["id"].as_str().unwrap());
    let channels = call(app, "GET", &uri, None, Some(token), None).await.body;
    channels.as_array().unwrap().iter().find(|c| c["kind"] == "voice").unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Quem é quem depois de ana (dona) e bia entrarem na voz.
struct Cena {
    ana_t: String,
    bia_t: String,
    guild_id: String,
    voice: String,
    bia: String,
}

/// ana (dona) com um servidor e bia dentro dele, na voz (o Nexus avisa que entrou, conexão 55).
async fn ana_bia_na_voz(h: &Harness) -> Cena {
    let (ana_t, _ana) = ids(&register(&h.app, "ana").await);
    let (bia_t, bia) = ids(&register(&h.app, "bia").await);
    let guild = call(&h.app, "POST", "/guilds", Some(json!({"name": "Clube"})), Some(&ana_t), None)
        .await
        .body;
    let voice = voice_channel(&h.app, &ana_t, &guild).await;
    let invite = invite_path(&h.app, &ana_t, &guild).await;
    assert_eq!(
        call(&h.app, "POST", &invite, None, Some(&bia_t), None).await.status,
        StatusCode::OK
    );
    assert_eq!(send_notice(&h.app, &notice("entrou", &voice, &bia, 55)).await, StatusCode::OK);
    Cena { ana_t, bia_t, guild_id: guild["id"].as_str().unwrap().to_owned(), voice, bia }
}

#[sqlx::test(migrations = "../migrations")]
async fn sair_do_servidor_pelo_botao_tira_da_sala_do_nexus(db: PgPool) {
    let h = harness(db);
    let Cena { bia_t, guild_id, voice, bia, .. } = ana_bia_na_voz(&h).await;

    let leave = format!("/guilds/{guild_id}/members/@me");
    assert_eq!(
        call(&h.app, "DELETE", &leave, None, Some(&bia_t), None).await.status,
        StatusCode::NO_CONTENT
    );

    assert!(
        h.rooms.removed().iter().any(|(c, u)| c == &voice && u == &bia),
        "o servidor tira bia da sala do Nexus ao sair pelo botão: {:?}",
        h.rooms.removed()
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn o_dono_expulsa_e_tira_da_sala(db: PgPool) {
    let h = harness(db);
    let Cena { ana_t, guild_id, voice, bia, .. } = ana_bia_na_voz(&h).await;

    let kick = format!("/guilds/{guild_id}/members/{bia}");
    assert_eq!(
        call(&h.app, "DELETE", &kick, None, Some(&ana_t), None).await.status,
        StatusCode::NO_CONTENT
    );
    assert!(
        h.rooms.removed().iter().any(|(c, u)| c == &voice && u == &bia),
        "a expulsão tira bia da sala do Nexus"
    );
}

#[sqlx::test(migrations = "../migrations")]
async fn apagar_o_servidor_tira_todos_da_sala(db: PgPool) {
    let h = harness(db);
    let Cena { ana_t, guild_id, voice, bia, .. } = ana_bia_na_voz(&h).await;

    assert_eq!(
        call(&h.app, "DELETE", &format!("/guilds/{guild_id}"), None, Some(&ana_t), None)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert!(
        h.rooms.removed().iter().any(|(c, u)| c == &voice && u == &bia),
        "apagar o servidor tira bia da sala do Nexus"
    );
}

/// A reconferência periódica (`remove_non_members`) tira da sala do Nexus quem já não é membro do
/// servidor, e deixa quem é. Cobre o laço do `sync_presence`, que o Nexus de verdade alimenta.
#[sqlx::test(migrations = "../migrations")]
async fn a_reconferencia_tira_quem_nao_e_mais_membro(db: PgPool) {
    let h = harness(db);
    let (ana_t, ana) = ids(&register(&h.app, "ana").await);
    let (_eve_t, eve) = ids(&register(&h.app, "eve").await); // registrada, mas não entra no servidor
    let guild = call(&h.app, "POST", "/guilds", Some(json!({"name": "Clube"})), Some(&ana_t), None)
        .await
        .body;
    let voice = voice_channel(&h.app, &ana_t, &guild).await;
    let ch = proto::ChannelId(voice.parse().unwrap());
    // Semeia os dois na sala do Nexus: a dona (membro) e eve (não-membro).
    h.state.rooms_presence.joined(ch, proto::UserId(ana.parse().unwrap()), 1);
    h.state.rooms_presence.joined(ch, proto::UserId(eve.parse().unwrap()), 2);

    call_server::routes::remove_non_members(&h.state).await.unwrap();

    let removed = h.rooms.removed();
    assert!(
        removed.iter().any(|(c, u)| c == &voice && u == &eve),
        "tira o não-membro: {removed:?}"
    );
    assert!(!removed.iter().any(|(_, u)| u == &ana), "não tira a dona, que é membro: {removed:?}");
}
