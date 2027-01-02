//! Editar e apagar as próprias mensagens, entre dois celulares e com um deles fechado.

use sqlx::PgPool;

use super::*;

/// Os ids das mensagens, na ordem da conversa.
fn ids(device: &Device, channel: &str) -> Vec<String> {
    device.app.chat(channel).unwrap().messages.into_iter().map(|m| m.id).collect()
}

async fn say(device: &Device, channel: &str, text: &str) {
    device.app.send(channel, text.into()).unwrap();
    device
        .until("entregar", |a| {
            a.chat(channel).unwrap().messages.last().unwrap().delivery == Delivery::Sent
        })
        .await;
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn an_edit_and_a_deletion_reach_the_other_side(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;
    for text in ["bom dai", "ops"] {
        say(&ana, &channel, text).await;
    }
    bia.until("receber", |_| bia.texts(&channel).len() == 2).await;

    let [first, second] = ids(&ana, &channel).try_into().unwrap();
    ana.app.edit_message(channel.clone(), first.clone(), "bom dia".into()).await.unwrap();
    assert_eq!(ana.texts(&channel), ["bom dia", "ops"], "sem esperar o evento");
    ana.app.delete_message(channel.clone(), second.clone()).await.unwrap();
    assert_eq!(ana.texts(&channel), ["bom dia"]);
    bia.until("mudar", |_| bia.texts(&channel) == ["bom dia"]).await;
    bia.until("contar uma", |a| a.home().unwrap().pending == 1).await;
    bia.until("a lista", |a| a.home().unwrap().conversations[0].preview == "bom dia").await;
    assert!(bia.app.chat(&channel).unwrap().messages[0].edited);

    // Outro aparelho já a tinha apagado: o resultado é o pedido.
    ana.app.delete_message(channel.clone(), second).await.unwrap();
    let err = bia.app.edit_message(channel.clone(), first.clone(), "não".into()).await;
    assert_eq!(text(&err.unwrap_err()), "você só pode mudar as suas próprias mensagens");
    let err = ana.app.edit_message(channel.clone(), first, " ".into()).await.unwrap_err();
    assert_eq!(text(&err), "a mensagem não pode ficar vazia");
    assert!(ana.app.delete_message(channel, "envio-1".into()).await.is_err());
}

#[sqlx::test(migrator = "MIGRATIONS")]
async fn what_changed_with_the_app_closed_shows_when_it_opens(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;
    for text in ["um", "dois", "três"] {
        say(&ana, &channel, text).await;
    }
    bia.until("receber", |_| bia.texts(&channel).len() == 3).await;
    // E um grupo, com uma mensagem não lida que vai sumir.
    let pc = server.desktop("ana").await;
    let guild = pc.create_guild("Turma").await.unwrap().id;
    let papo = pc.channels(guild).await.unwrap().remove(0).id;
    let ask =
        CreateInviteRequest { expires_in: InviteDuration::OneHour, max_uses: None, note: None };
    let code = pc.create_invite(guild, &ask).await.unwrap().code;
    bia.app.join_guild(code).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let news = pc.send_message(papo, "ops").await.unwrap().id;
    bia.until("o ponto", |a| a.home().unwrap().guilds[0].unread).await;
    bia.app.back();
    let (dir, phone) = (bia.dir, bia.phone);
    drop(bia.app);

    let [first, second, third] = ids(&ana, &channel).try_into().unwrap();
    ana.app.edit_message(channel.clone(), first, "um!".into()).await.unwrap();
    ana.app.delete_message(channel.clone(), second).await.unwrap();
    pc.delete_message(papo, news).await.unwrap();

    let bia = Device::open(&server, dir, phone);
    bia.app.show_chat(Some(channel.clone()));
    bia.until("atualizar", |_| bia.texts(&channel) == ["um!", "três"]).await;
    bia.until("o ponto sair", |a| !a.home().unwrap().guilds[0].unread).await;

    // Com a conversa fechada, a lista percebe que a última já não existe.
    bia.app.show_chat(None);
    bia.app.back();
    let (dir, phone) = (bia.dir, bia.phone);
    drop(bia.app);
    ana.app.delete_message(channel.clone(), third).await.unwrap();
    let bia = Device::open(&server, dir, phone);
    bia.until("a lista", |a| a.home().unwrap().conversations[0].preview == "um!").await;
}

/// A busca de quem volta pede a página maior: com a de 50, o app acharia que não há nada antes dela.
#[sqlx::test(migrator = "MIGRATIONS")]
async fn a_chat_with_many_messages_comes_back_whole(db: PgPool) {
    let server = Server::start(db).await;
    let ana = Device::registered(&server, "ana").await;
    let bia = Device::registered(&server, "bia").await;
    let channel = ana.befriend(&bia).await;
    say(&ana, &channel, "a primeira").await;
    bia.until("receber", |_| bia.texts(&channel).len() == 1).await;
    bia.app.show_chat(Some(channel.clone()));
    bia.app.back();
    let (dir, phone) = (bia.dir, bia.phone);
    drop(bia.app);
    // Direto no banco, para não esbarrar no limite de envio.
    for n in 0..60 {
        sqlx::query(
            "INSERT INTO messages (id, channel_id, author_id, content)
             SELECT $1, channel_id, author_id, $2 FROM messages WHERE content = 'a primeira'",
        )
        .bind(uuid::Uuid::now_v7())
        .bind(format!("a {n}"))
        .execute(&server.db)
        .await
        .unwrap();
    }

    let bia = Device::open(&server, dir, phone);
    bia.app.show_chat(Some(channel.clone()));
    bia.until("todas", |_| bia.texts(&channel).len() == 61).await;
    assert_eq!(bia.texts(&channel)[0], "a primeira");
}
