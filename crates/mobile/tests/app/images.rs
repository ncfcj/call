//! As imagens das mensagens, contra o servidor de verdade.

use call_mobile::{
    images::{Chosen, image_rules, upload_size},
    profile::Size,
};

use super::*;

fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 88);
    image::RgbImage::from_pixel(width, height, image::Rgb([200, 80, 30]))
        .write_with_encoder(encoder)
        .unwrap();
    out
}

fn chosen(width: u32, height: u32) -> Chosen {
    let size = Size { width, height };
    Chosen { jpeg: jpeg(width, height), thumb: b"mini".to_vec(), size }
}

/// Os arquivos de imagens que ainda não saíram do celular; cada uma tem dois.
fn waiting(device: &Device) -> usize {
    std::fs::read_dir(device.dir.path().join("anexos")).map_or(0, Iterator::count)
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8])
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn images_go_to_the_friend_and_leave_the_phone(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;
    for (width, height) in [(60, 40), (30, 90), (10, 10)] {
        ana.app.attach(channel.clone(), chosen(width, height)).await.unwrap();
    }
    let attached = |d: &Device| d.app.chat(&channel).unwrap().attached;
    let unwanted = attached(&ana).pop().unwrap().id;
    ana.app.detach(&channel, &unwanted);
    assert_eq!((attached(&ana).len(), waiting(&ana)), (2, 4));

    // O rascunho com imagens sobrevive ao app fechar.
    let ana = ana.reopen(&server);
    ana.online().await;
    let kept = attached(&ana);
    assert_eq!((kept.len(), waiting(&ana)), (2, 4));
    assert_eq!(ana.app.thumb(kept[0].id.clone()).await.unwrap(), b"mini");
    assert_eq!(ana.app.image(kept[0].id.clone()).await.unwrap(), jpeg(60, 40));

    ana.app.send(&channel, " \n".into()).unwrap();
    assert!(attached(&ana).is_empty());
    // A conversa nova pode ainda não ter chegado ao celular da bia.
    let last = |d: &Device| d.app.chat(&channel)?.messages.pop();
    ana.until("entregar", |_| last(&ana).is_some_and(|m| m.delivery == Delivery::Sent)).await;
    bia.until("receber", |_| last(&bia).is_some()).await;
    let message = last(&bia).unwrap();
    assert_eq!(message.text, "");
    let sizes: Vec<_> = message.images.iter().map(|i| (i.width, i.height)).collect();
    assert_eq!(sizes, [(60, 40), (30, 90)], "na ordem escolhida");
    ana.until("sair do celular", |_| waiting(&ana) == 0).await;

    let id = message.images[0].id.clone();
    assert_eq!(ana.app.thumb(id.clone()).await.unwrap(), b"mini", "a sua não desce de novo");
    let thumb = bia.app.thumb(id.clone()).await.unwrap();
    assert!(is_jpeg(&thumb) && is_jpeg(&bia.app.image(id.clone()).await.unwrap()));

    // Sem servidor, a miniatura que já desceu aparece; a inteira, não.
    server.task.abort();
    let _ = server.task.await;
    assert_eq!(bia.app.thumb(id.clone()).await.unwrap(), thumb);
    bia.app.image(id).await.unwrap_err();
    bia.app.thumb("../estado.json".into()).await.unwrap_err();
    ana.app.attach(channel, chosen(5, 5)).await.unwrap();
    bia.app.logout().await;
    ana.app.logout().await;
    assert!(!bia.saved() && !ana.saved(), "nenhuma imagem fica");
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn what_did_not_go_stays_until_you_give_up(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;
    let failed = |d: &Device| {
        let last = d.app.chat(&channel).unwrap().messages.pop();
        last.filter(|m| m.delivery == Delivery::Failed)
    };

    // O servidor recusa o que não é imagem, e a mensagem fica para tentar de novo.
    let broken = Chosen { jpeg: b"nada".to_vec(), ..chosen(9, 9) };
    ana.app.attach(channel.clone(), broken).await.unwrap();
    ana.app.send(&channel, "olha".into()).unwrap();
    ana.until("recusar", |_| failed(&ana).is_some() && ana.notices().len() == 1).await;
    let message = failed(&ana).unwrap();
    assert_eq!((message.images.len(), waiting(&ana)), (1, 2));
    ana.app.discard(&message.id);
    assert_eq!(waiting(&ana), 0);

    // O arquivo sumiu do celular: não vai uma mensagem pela metade.
    ana.app.attach(channel.clone(), chosen(9, 9)).await.unwrap();
    std::fs::remove_dir_all(ana.dir.path().join("anexos")).unwrap();
    ana.app.send(&channel, "olha".into()).unwrap();
    ana.until("perder", |_| failed(&ana).is_some() && ana.notices().len() == 2).await;
    assert!(ana.notices()[1].contains("se perdeu"));
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn an_image_out_of_the_rules_is_not_attached(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;
    let rules = image_rules();
    assert_eq!((rules.max_images, rules.max_bytes, rules.quality), (4, 5_242_880, 88));
    assert_eq!(rules.thumb_side, 640);
    assert_eq!(upload_size(8192, 100), Size { width: 4096, height: 50 });

    let sized = |bytes: usize| Chosen { jpeg: vec![0; bytes], ..chosen(9, 9) };
    ana.app.attach(channel.clone(), sized(rules.max_bytes as usize + 1)).await.unwrap_err();
    let huge = Chosen { size: Size { width: 5000, height: 10 }, ..chosen(9, 9) };
    ana.app.attach(channel.clone(), huge).await.unwrap_err();
    ana.app.attach(channel.clone(), sized(rules.max_bytes as usize)).await.unwrap();
    for _ in 1..rules.max_images {
        ana.app.attach(channel.clone(), chosen(9, 9)).await.unwrap();
    }
    let err = ana.app.attach(channel.clone(), chosen(9, 9)).await.unwrap_err();
    assert_eq!(text(&err), "Cada mensagem leva até 4 imagens.");
    assert_eq!(waiting(&ana), 8, "a que não coube não ocupa espaço");
}
