//! O perfil: a foto, o banner, o status e os textos, contra o servidor de verdade.

use call_mobile::{
    profile::{Framing, PictureKind, check_texts},
    view::{Friendship, Status},
};

use super::*;

/// Os pixels de uma imagem de uma cor só, no tamanho que o servidor espera.
fn pixels(kind: PictureKind, tone: u8) -> Vec<u8> {
    let size = Framing::new(kind, 10, 10).output();
    vec![tone; (size.width * size.height * 3) as usize]
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn a_photo_reaches_the_friend_and_stays_on_the_phone(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    ana.befriend(&bia).await;
    let photo = PictureKind::Photo;
    let err = ana.app.set_picture(photo, vec![0; 10]).await.unwrap_err();
    assert!(!text(&err).is_empty());

    let id = ana.app.set_picture(photo, pixels(photo, 200)).await.unwrap();
    assert!(id.is_some());
    assert_eq!(ana.app.home().unwrap().me.photo, id, "sem esperar o aviso do servidor");
    bia.until("a foto da Ana", |a| a.home().unwrap().friends[0].photo == id).await;
    let id = id.unwrap();
    let jpeg = bia.app.picture(photo, id.clone()).await.unwrap();
    assert!(jpeg.starts_with(&[0xFF, 0xD8]), "é um JPEG");

    // A mesma foto, sem servidor.
    server.task.abort();
    let _ = server.task.await;
    assert_eq!(bia.app.picture(photo, id.clone()).await.unwrap(), jpeg);
    ana.app.picture(photo, id).await.unwrap_err();
    ana.app.picture(photo, "../estado.json".into()).await.unwrap_err();
    bia.app.logout().await;
    assert!(!bia.saved(), "nem a foto dos outros fica no celular");
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn the_profile_is_written_here_and_read_there(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    bia.befriend(&ana).await;
    let me = ana.app.home().unwrap().me.id;
    let empty = ana.app.profile(me.clone()).await.unwrap();
    assert_eq!((empty.banner, empty.texts.about.as_str()), (None, ""));
    assert!(empty.since_ms > 1_700_000_000_000, "em milissegundos");

    let texts = check_texts("Oi!", "Celeste, Hades", "ana").texts.unwrap();
    let banner = PictureKind::Banner;
    assert_eq!(ana.app.save_profile(texts.clone()).await.unwrap().texts, texts);
    let id = ana.app.set_picture(banner, pixels(banner, 90)).await.unwrap();
    let seen = bia.app.profile(me.clone()).await.unwrap();
    assert_eq!((seen.texts, &seen.banner), (texts, &id));
    let jpeg = bia.app.picture(banner, id.unwrap()).await.unwrap();
    assert!(jpeg.starts_with(&[0xFF, 0xD8]));
    ana.app.remove_picture(banner).await.unwrap();
    assert_eq!(bia.app.profile(me).await.unwrap().banner, None);

    let photo = PictureKind::Photo;
    ana.app.set_picture(photo, pixels(photo, 1)).await.unwrap();
    ana.app.remove_picture(photo).await.unwrap();
    assert_eq!(ana.app.home().unwrap().me.photo, None);
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn the_invisible_looks_offline_to_the_others(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    bia.befriend(&ana).await;
    let me = ana.app.home().unwrap().me.id;
    let seen = |a: &CallApp| {
        let card = a.card(&me, None).unwrap();
        assert_eq!(card.friendship, Friendship::Friend);
        (card.person.online, card.person.status)
    };
    ana.app.set_status(Status::Busy).await.unwrap();
    bia.until("ocupada", |a| seen(a) == (true, Status::Busy)).await;
    ana.app.set_status(Status::Invisible).await.unwrap();
    assert_eq!(ana.app.home().unwrap().me.status, Status::Invisible);
    bia.until("offline", |a| !seen(a).0).await;
    assert_ne!(seen(&bia.app).1, Status::Invisible);
    ana.app.set_status(Status::Available).await.unwrap();
    bia.until("de volta", |a| seen(a) == (true, Status::Available)).await;
}

/// Sem a conexão dos avisos, só a resposta do pedido pode contar a mudança.
#[sqlx::test(migrator = "MIGRATIONS")]
async fn your_changes_show_without_waiting_for_the_event(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    server.silent.store(true, SeqCst);
    let ana = ana.reopen(&server);
    ana.until("a sessão renovar", |a| {
        matches!(a.home().unwrap().connection, Connection::Waiting { .. })
    })
    .await;
    let me = || ana.app.home().unwrap().me;

    ana.app.set_status(Status::Busy).await.unwrap();
    assert_eq!(me().status, Status::Busy);
    let photo = PictureKind::Photo;
    let id = ana.app.set_picture(photo, pixels(photo, 200)).await.unwrap();
    assert!(id.is_some());
    assert_eq!(me().photo, id);
    ana.app.remove_picture(photo).await.unwrap();
    assert_eq!(me().photo, None);
    assert_ne!(ana.app.home().unwrap().connection, Connection::Online);
}
