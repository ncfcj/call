use proto::{CallEndReason, ErrorCode};

use super::{fixtures::*, *};
use crate::view::Status;

/// Eu e a Ana, amigos, com a conversa 20 já carregada até a mensagem 5.
fn talking() -> State {
    let mut state = signed_in();
    state.relate(friend(ANA, true));
    state.set_dms(vec![dm(20, ANA, Some(5))]);
    state.page(cid(20), Page::Latest, vec![msg(4, 20, ME), msg(5, 20, ANA)]);
    state.marks.saw(cid(20), Some(mid(5)));
    state
}

/// O servidor 1, da Bia, com os canais 10 (texto) e 11 (voz) e nós três.
fn in_guild() -> State {
    let mut state = signed_in();
    state.set_guilds(vec![guild(1, BIA)]);
    state.channels.insert(gid(1), vec![voice(11, 1), text(10, 1)]);
    let owner = Member { is_owner: true, ..member(BIA) };
    state.members.insert(gid(1), vec![member(ME), member(ANA), owner]);
    state
}

fn texts(state: &State, channel: u128) -> Vec<String> {
    let chat = state.chat(cid(channel), at(0)).unwrap();
    chat.messages.into_iter().map(|m| m.text).collect()
}

fn unread(state: &State) -> u32 {
    state.home().unwrap().conversations[0].unread
}

fn hello(ttl: Option<u32>) -> ServerEvent {
    ServerEvent::Hello {
        heartbeat_interval_ms: 1,
        user_id: uid(ME),
        message_ttl_days: ttl,
        admin: false,
    }
}

fn sits(user: u128, channel: Option<u128>) -> VoiceState {
    VoiceState {
        guild_id: gid(1),
        user_id: uid(user),
        channel_id: channel.map(cid),
        muted: false,
        deafened: false,
        screen: false,
        camera: false,
        join_sound: None,
        leave_sound: None,
        call_ms: None,
        away_ms: None,
    }
}

// --- Conexão --------------------------------------------------------------------------------

#[test]
fn connecting_asks_for_everything_that_may_have_changed() {
    let mut state = talking();
    state.set_guilds(vec![guild(1, ME)]);
    state.channels.insert(gid(1), vec![text(10, 1)]);
    state.members.insert(gid(1), vec![member(ME)]);
    state.page(cid(10), Page::Latest, vec![]);
    let effects = state.connected();
    for wanted in [
        Effect::Guilds,
        Effect::Friends,
        Effect::Dms,
        Effect::Subscribe(gid(1)),
        Effect::After(cid(20), mid(5)),
        Effect::Latest(cid(10)),
        Effect::Members(gid(1)),
        Effect::Channels(gid(1)),
    ] {
        assert!(effects.contains(&wanted), "faltou {wanted:?}");
    }
    assert_eq!(effects.len(), 8);
    let home = state.home().unwrap();
    assert_eq!(home.connection, Connection::Online);
    assert!(home.me.online);
}

#[test]
fn without_a_connection_nobody_is_online_or_typing() {
    let mut state = in_guild();
    state.relate(friend(ANA, true));
    let subscribed = ServerEvent::Subscribed {
        guild_id: gid(1),
        online: vec![uid(ANA)],
        voice: vec![sits(ANA, Some(11))],
        music: vec![],
    };
    state.apply(subscribed, at(0));
    let typing =
        ServerEvent::TypingStart { guild_id: gid(1), channel_id: cid(10), user_id: uid(ANA) };
    state.apply(typing, at(0));
    let page = state.guild_page(gid(1)).unwrap();
    assert!(page.members[0].person.online, "a Ana vem antes por estar online");
    assert_eq!(page.voice[0].people, ["Ana"]);
    assert!(state.chat(cid(10), at(0)).unwrap().typing.is_some());

    state.disconnected(Connection::Waiting { in_secs: 3 });
    let page = state.guild_page(gid(1)).unwrap();
    assert!(page.members.iter().all(|m| !m.person.online));
    assert!(page.voice[0].people.is_empty());
    assert_eq!(state.chat(cid(10), at(0)).unwrap().typing, None);
    let home = state.home().unwrap();
    assert!(!home.friends[0].online);
    assert!(!home.me.online);
    assert_eq!(home.connection, Connection::Waiting { in_secs: 3 });
    assert_eq!(signed_in().home().unwrap().connection, Connection::Connecting);
}

#[test]
fn messages_past_the_deadline_leave_the_phone() {
    let mut state = talking();
    let day = 24 * 60 * 60;
    state.apply(hello(None), at(40 * day));
    assert_eq!(texts(&state, 20).len(), 2, "servidor sem prazo");
    state.apply(hello(Some(30)), at(30 * day + 5));
    assert_eq!(texts(&state, 20), ["msg 5"]);
}

// --- Mensagens ------------------------------------------------------------------------------

#[test]
fn a_message_from_a_friend_counts_as_unread_until_the_chat_is_on_screen() {
    let mut state = talking();
    assert_eq!(unread(&state), 0);
    assert!(state.apply(ServerEvent::MessageCreate(msg(6, 20, ANA)), at(6)).is_empty());
    assert_eq!(unread(&state), 1);
    assert_eq!(state.home().unwrap().pending, 1);
    assert_eq!(state.dms[0].last_message_id, Some(mid(6)));

    assert!(state.open(Some(cid(20))).is_empty(), "já está no celular");
    assert_eq!(unread(&state), 0);
    state.apply(ServerEvent::MessageCreate(msg(7, 20, ANA)), at(7));
    assert_eq!(unread(&state), 0, "chegou com a conversa na tela");
    state.open(None);
    state.apply(ServerEvent::MessageCreate(msg(8, 20, ANA)), at(8));
    assert_eq!(unread(&state), 1);
    state.apply(ServerEvent::MessageCreate(msg(9, 20, ME)), at(9));
    assert_eq!(unread(&state), 1, "a sua, de outro aparelho, não conta");
}

#[test]
fn reading_never_goes_back() {
    let mut state = talking();
    state.marks.saw(cid(20), Some(mid(9)));
    state.open(Some(cid(20)));
    assert_eq!(state.marks.last_read(cid(20)), Some(mid(9)));
}

#[test]
fn a_chat_not_on_the_phone_yet_is_fetched() {
    let mut state = signed_in();
    assert_eq!(
        state.set_dms(vec![dm(20, ANA, Some(5)), dm(21, BIA, None)]),
        [Effect::Latest(cid(20)), Effect::Reads]
    );
    let effects = state.apply(ServerEvent::MessageCreate(msg(6, 20, ANA)), at(6));
    assert_eq!(effects, [Effect::Latest(cid(20))]);
    let effects = state.apply(ServerEvent::MessageCreate(msg(7, 99, ANA)), at(7));
    assert_eq!(effects, [Effect::Dms], "o amigo acabou de abrir a conversa");
    assert_eq!(state.open(Some(cid(21))), [Effect::Latest(cid(21))]);
}

#[test]
fn a_new_phone_starts_with_everything_read_when_nobody_knows() {
    let mut state = State { synced: false, ..signed_in() };
    state.set_dms(vec![dm(20, ANA, Some(5)), dm(21, BIA, None)]);
    state.page(cid(20), Page::Latest, vec![msg(4, 20, ANA), msg(5, 20, ANA)]);
    assert_eq!(unread(&state), 0, "ainda não se sabe");
    state.set_reads(None);
    assert_eq!(unread(&state), 0);
    // Da segunda vez em diante, o que chegou com o app fechado é novidade.
    state.set_dms(vec![dm(20, ANA, Some(5)), dm(21, BIA, Some(8))]);
    state.page(cid(21), Page::Latest, vec![msg(8, 21, BIA)]);
    assert_eq!(unread(&state), 1);
}

#[test]
fn a_new_phone_learns_from_the_server_what_is_unread() {
    let mut state = State { synced: false, ..signed_in() };
    state.set_dms(vec![dm(20, ANA, Some(5)), dm(21, BIA, Some(8)), dm(22, 9, None)]);
    state.page(cid(20), Page::Latest, vec![msg(4, 20, ANA), msg(5, 20, ANA)]);
    state.page(cid(21), Page::Latest, vec![msg(8, 21, BIA)]);
    let reads = |read: Option<u128>| {
        [(20, read, Some(5)), (21, None, Some(8)), (22, None, None)].map(|(c, read, unread)| {
            ReadState { channel_id: cid(c), read: read.map(mid), unread: unread.map(mid) }
        })
    };
    state.set_reads(Some(&reads(Some(4))));
    let counts = |s: &State| s.home().unwrap().conversations.iter().map(|c| c.unread).collect();
    let now: Vec<u32> = counts(&state);
    assert_eq!(now, [0, 1], "a da Bia, que nenhum aparelho marcou, não é novidade");
    assert_eq!(state.marks.take_untold(), [(cid(21), mid(8))]);

    state.open(Some(cid(20)));
    assert_eq!(state.marks.take_untold(), [(cid(20), mid(5))]);
    // Perdido o aviso, a conexão seguinte o repete.
    state.set_reads(Some(&reads(Some(4))));
    assert_eq!(state.marks.take_untold(), [(cid(20), mid(5)), (cid(21), mid(8))]);
}

#[test]
fn reading_elsewhere_clears_it_here() {
    let mut state = talking();
    state.apply(ServerEvent::MessageCreate(msg(6, 20, ANA)), at(6));
    assert_eq!(unread(&state), 1);
    let read = ServerEvent::ReadUpdate { channel_id: cid(20), message_id: mid(6) };
    assert!(state.apply(read, at(7)).is_empty());
    assert_eq!(unread(&state), 0);
}

#[test]
fn a_page_that_overlaps_a_live_message_keeps_both() {
    let mut state = talking();
    state.apply(ServerEvent::MessageCreate(msg(7, 20, ANA)), at(7));
    state.page(cid(20), Page::Latest, vec![msg(5, 20, ANA), msg(6, 20, ANA)]);
    assert_eq!(texts(&state, 20), ["msg 4", "msg 5", "msg 6", "msg 7"]);
}

#[test]
fn only_a_full_page_says_there_is_more_history() {
    let page = |from: u128, count: u128| (from..from + count).map(|n| msg(n, 20, ANA)).collect();
    let mut state = signed_in();
    state.set_dms(vec![dm(20, ANA, None)]);
    let older = |s: &State| s.chat(cid(20), at(0)).unwrap().has_older;
    state.page(cid(20), Page::Latest, page(200, 50));
    assert!(older(&state));
    state.page(cid(20), Page::Older, page(150, 50));
    assert!(older(&state));
    state.page(cid(20), Page::Older, page(101, 49));
    assert!(!older(&state));
    assert_eq!(texts(&state, 20).len(), 149);
    let mut short = signed_in();
    short.set_dms(vec![dm(20, ANA, None)]);
    short.page(cid(20), Page::Latest, page(1, 49));
    assert!(!older(&short));
    // De uma conversa que saiu do celular no meio da busca.
    assert!(short.page(cid(77), Page::Older, page(1, 1)).is_empty());
}

#[test]
fn catching_up_goes_on_until_a_page_comes_short() {
    let page = |from: u128, count: u128| (from..from + count).map(|n| msg(n, 20, ANA)).collect();
    let mut state = talking();
    let effects = state.page(cid(20), Page::After, page(6, 100));
    assert_eq!(effects, [Effect::After(cid(20), mid(105))]);
    assert!(state.page(cid(20), Page::After, page(106, 99)).is_empty());
    assert_eq!(unread(&state), 199);
}

#[test]
fn a_channel_gets_a_dot_for_news_from_others() {
    let mut state = in_guild();
    let dot = |s: &State| {
        let page = s.guild_page(gid(1)).unwrap();
        assert_eq!(page.text[0].unread, s.home().unwrap().guilds[0].unread);
        page.text[0].unread
    };
    state.apply(ServerEvent::MessageCreate(msg(5, 10, ME)), at(5));
    assert!(!dot(&state), "a sua não é novidade");
    assert!(state.apply(ServerEvent::MessageCreate(msg(6, 10, ANA)), at(6)).is_empty());
    assert!(dot(&state));
    state.open(Some(cid(10)));
    assert!(!dot(&state));
    assert_eq!(state.marks.last_read(cid(10)), Some(mid(6)));
    state.open(None);

    state.page(cid(10), Page::Latest, vec![msg(6, 10, ANA)]);
    state.page(cid(10), Page::After, vec![msg(7, 10, ME)]);
    assert!(!dot(&state));
    state.page(cid(10), Page::After, vec![]);
    assert!(!dot(&state));
    state.page(cid(10), Page::After, vec![msg(8, 10, ANA)]);
    assert!(dot(&state), "chegou com a conexão caída");
}

#[test]
fn a_stranger_speaking_in_the_guild_reloads_the_members() {
    let mut state = in_guild();
    let effects = state.apply(ServerEvent::MessageCreate(msg(6, 10, 9)), at(6));
    assert_eq!(effects, [Effect::Members(gid(1))]);
    let gone = Message { author: None, ..msg(7, 10, ANA) };
    assert!(state.apply(ServerEvent::MessageCreate(gone), at(7)).is_empty());
    state.members.clear();
    assert!(state.apply(ServerEvent::MessageCreate(msg(8, 10, 9)), at(8)).is_empty());
}

#[test]
fn typing_shows_until_the_message_or_the_deadline() {
    let mut state = talking();
    let typing = ServerEvent::DmTyping { channel_id: cid(20), user_id: uid(ANA) };
    let shown = |s: &State, secs| s.chat(cid(20), at(secs)).unwrap().typing;
    state.apply(typing, at(10));
    assert_eq!(shown(&state, 17).as_deref(), Some("Ana está digitando..."));
    assert_eq!(shown(&state, 18), None);
    state.apply(ServerEvent::MessageCreate(msg(6, 20, ANA)), at(11));
    assert_eq!(shown(&state, 12), None);

    let mut state = in_guild();
    let typing = |user| ServerEvent::TypingStart {
        guild_id: gid(1),
        channel_id: cid(10),
        user_id: uid(user),
    };
    state.apply(typing(ANA), at(0));
    state.apply(typing(9), at(0));
    let shown = state.chat(cid(10), at(1)).unwrap().typing;
    assert_eq!(shown.as_deref(), Some("Ana, Alguém estão digitando..."));
}

#[test]
fn the_others_hear_you_are_typing_once_every_eight_seconds() {
    let mut state = talking();
    assert!(state.draft(cid(20), "o".into(), at(0)));
    assert!(!state.draft(cid(20), "oi".into(), at(7)));
    assert!(state.draft(cid(20), "oi!".into(), at(8)));
    assert!(state.draft(cid(21), "e aí".into(), at(9)), "outra conversa");
    assert!(!state.draft(cid(21), String::new(), at(30)), "apagou tudo");
    assert!(!state.drafts.contains_key(&cid(21)));
    assert_eq!(state.chat(cid(20), at(9)).unwrap().draft, "oi!");
    state.draft(cid(20), "oi".into(), at(40));
    state.enqueue(cid(20), "oi".into(), at(41));
    assert!(state.draft(cid(20), "e".into(), at(42)), "mensagem nova");
}

#[test]
fn chosen_images_go_with_the_next_message() {
    let mut state = talking();
    let chat = |s: &State| s.chat(cid(20), at(0)).unwrap();
    for n in 1..=4 {
        assert_eq!(chat(&state).room, 5 - n);
        assert!(state.attach(cid(20), picture(n)));
    }
    assert!(!state.attach(cid(20), picture(5)), "só cabem quatro");
    assert_eq!(state.room(cid(21)), 4, "cada conversa tem as suas");
    state.detach(cid(20), picture(2).id);
    state.detach(cid(21), picture(1).id);
    let heights = |images: &[ChatImage]| images.iter().map(|i| i.height).collect::<Vec<_>>();
    assert_eq!(heights(&chat(&state).attached), [1, 3, 4]);

    let sending = state.enqueue(cid(20), String::new(), at(9));
    state.attach(cid(20), picture(6));
    assert_eq!(heights(&chat(&state).attached), [6]);
    assert_eq!(heights(&chat(&state).messages.last().unwrap().images), [1, 3, 4]);
    let all = [1, 3, 4, 6].map(|n| picture(n).id);
    assert_eq!(state.unsent_images(), HashSet::from(all));

    // A resposta se perdeu, mas a mensagem chegou: ela é a que estava na fila.
    state.enqueue(cid(20), String::new(), at(10));
    let arrived = |n, images: &[u32]| Message {
        content: proto::image::IMAGE_ONLY.into(),
        images: images.iter().map(|&n| picture(n)).collect(),
        ..msg(n, 20, ME)
    };
    state.page(cid(20), Page::After, vec![arrived(6, &[7, 8])]);
    assert_eq!(state.outbox.len(), 2, "outra, com duas imagens");
    state.page(cid(20), Page::After, vec![arrived(7, &[7, 8, 9])]);
    assert!(state.outbox.iter().all(|o| o.id != sending.id));
    assert_eq!(state.outbox.len(), 1);
}

#[test]
fn an_image_never_shows_as_its_stand_in_text() {
    let mut state = talking();
    let mut seen = |n, content: &str, images: u32| {
        let images = (1..=images).map(picture).collect();
        let message = Message { content: content.into(), images, ..msg(n, 20, ANA) };
        state.apply(ServerEvent::MessageCreate(message), at(6));
        let preview = state.home().unwrap().conversations.remove(0).preview;
        (texts(&state, 20).pop().unwrap(), preview)
    };
    let stand_in = proto::image::IMAGE_ONLY;
    assert_eq!(seen(6, stand_in, 1), (String::new(), "Imagem".into()));
    assert_eq!(seen(7, stand_in, 3), (String::new(), "3 imagens".into()));
    assert_eq!(seen(8, "olha", 2), ("olha".into(), "olha".into()));
    assert_eq!(seen(9, stand_in, 0).1, stand_in, "alguém escreveu isso");
}

#[test]
fn links_come_with_their_place_in_utf_16() {
    let mut state = talking();
    let text = "🎉 é https://a.com/x, 🎉 www.b.com e https://\u{430}.com";
    state.page(cid(20), Page::Latest, vec![Message { content: text.into(), ..msg(6, 20, ANA) }]);
    let last = state.chat(cid(20), at(6)).unwrap().messages.pop().unwrap();
    let units: Vec<u16> = text.encode_utf16().collect();
    let seen: Vec<_> = last
        .links
        .iter()
        .map(|l| {
            let place = &units[l.start as usize..l.end as usize];
            (String::from_utf16(place).unwrap(), l.url.as_str(), l.real_site.as_deref())
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("https://a.com/x".to_owned(), "https://a.com/x", None),
            ("www.b.com".to_owned(), "https://www.b.com/", None),
            ("https://\u{430}.com".to_owned(), "https://xn--80a.com/", Some("xn--80a.com")),
        ]
    );
}

#[test]
fn leaving_a_guild_drops_its_chosen_images() {
    let mut state = in_guild();
    state.attach(cid(10), picture(1));
    state.forget_guild(gid(1));
    assert!(state.unsent_images().is_empty());
}

// --- Envio ----------------------------------------------------------------------------------

#[test]
fn a_sent_message_goes_from_sending_to_delivered() {
    let mut state = talking();
    state.draft(cid(20), "oi".into(), at(9));
    state.open(Some(cid(20)));
    let out = state.enqueue(cid(20), "oi".into(), at(10));
    let chat = state.chat(cid(20), at(10)).unwrap();
    assert_eq!(chat.draft, "");
    let last = chat.messages.last().unwrap();
    assert_eq!((last.text.as_str(), last.delivery, last.mine), ("oi", Delivery::Sending, true));
    assert_eq!(
        (last.id.as_str(), last.author.as_str(), last.at_ms),
        ("envio-1", "Eu Mesmo", at(10).timestamp_millis())
    );
    assert_eq!(last.author_id, Some(uid(ME).to_string()));
    assert!(last.starts_group, "a anterior é da Ana");

    let other = state.enqueue(cid(20), "oi".into(), at(11));
    assert_eq!((out.id, other.id), (1, 2));
    assert!(!state.chat(cid(20), at(10)).unwrap().messages[3].starts_group);
    state.sent(out.id, Message { content: "oi".into(), ..msg(10, 20, ME) });
    let chat = state.chat(cid(20), at(10)).unwrap();
    let deliveries: Vec<_> = chat.messages.iter().map(|m| m.delivery).collect();
    assert_eq!(deliveries, [Delivery::Sent, Delivery::Sent, Delivery::Sent, Delivery::Sending]);
    assert_eq!(state.dms[0].last_message_id, Some(mid(10)));
    assert_eq!(state.marks.last_read(cid(20)), Some(mid(10)));
    assert_eq!(state.outbox, [other]);
}

#[test]
fn a_failed_message_can_be_tried_again_or_dropped() {
    let mut state = talking();
    let out = state.enqueue(cid(20), "oi".into(), at(10));
    let next = state.enqueue(cid(20), "tudo bem?".into(), at(11));
    assert_eq!(state.retry(out.id), None, "ainda está indo");
    state.discard(out.id);
    assert_eq!(state.outbox.len(), 2, "não dá para desistir do que está indo");
    state.failed(out.id);
    let chat = state.chat(cid(20), at(10)).unwrap();
    assert_eq!(chat.messages[2].delivery, Delivery::Failed);
    assert_eq!(chat.messages[3].delivery, Delivery::Sending);
    assert_eq!(state.retry(next.id), None);
    assert_eq!(state.retry(out.id), Some(out.clone()));
    state.failed(out.id);
    state.discard(next.id);
    assert_eq!(state.outbox.len(), 2);
    state.discard(out.id);
    assert_eq!(state.outbox, [next]);
}

#[test]
fn a_message_whose_answer_got_lost_is_not_shown_twice() {
    let mine = |n, text: &str| Message { content: text.into(), ..msg(n, 20, ME) };
    let mut state = talking();
    let out = state.enqueue(cid(20), "oi".into(), at(10));
    state.failed(out.id);
    state.enqueue(cid(21), "oi".into(), at(10));
    // Da Ana, antiga, ou de outro texto: não é a que estava na fila.
    state.page(cid(20), Page::After, vec![Message { content: "oi".into(), ..msg(11, 20, ANA) }]);
    state.page(cid(20), Page::Latest, vec![mine(4, "oi")]);
    state.page(cid(20), Page::After, vec![mine(12, "outra")]);
    state.page(cid(20), Page::Latest, vec![mine(12, "oi")]);
    assert_eq!(state.outbox.len(), 2);
    state.page(cid(20), Page::After, vec![mine(13, "oi")]);
    assert_eq!(state.outbox.len(), 1);
    assert_eq!(state.outbox[0].channel, cid(21));
}

// --- Amigos ---------------------------------------------------------------------------------

#[test]
fn friends_and_requests_have_their_own_lists() {
    let mut state = signed_in();
    let rel = |n, relation| Relationship { user: user(n), relation, online: false };
    state.apply(ServerEvent::FriendUpdate(rel(ANA, Relation::Incoming)), at(0));
    state.apply(ServerEvent::FriendUpdate(rel(BIA, Relation::Outgoing)), at(0));
    let names = |list: &[Person]| list.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    let home = state.home().unwrap();
    assert_eq!(
        (names(&home.incoming), names(&home.outgoing)),
        (vec!["Ana".into()], vec!["bia".into()])
    );
    assert_eq!(home.pending, 1, "pedido a responder");

    state.apply(ServerEvent::FriendUpdate(friend(ANA, false)), at(0));
    state.apply(ServerEvent::FriendUpdate(friend(BIA, false)), at(0));
    let home = state.home().unwrap();
    assert_eq!(names(&home.friends), ["Ana", "bia"], "sem ligar para maiúsculas");
    assert_eq!(home.pending, 0);
    let online = |user, status| ServerEvent::FriendPresence { user_id: uid(user), status };
    state.apply(online(BIA, PresenceStatus::Online), at(0));
    let home = state.home().unwrap();
    assert_eq!(names(&home.friends), ["bia", "Ana"], "quem está online vem antes");
    assert_eq!((home.friends[0].online, home.friends[1].online), (true, false));
    state.apply(online(BIA, PresenceStatus::Offline), at(0));
    assert_eq!(names(&state.home().unwrap().friends), ["Ana", "bia"]);
    state.apply(ServerEvent::FriendUpdate(rel(ANA, Relation::None)), at(0));
    assert_eq!(names(&state.home().unwrap().friends), ["bia"]);
}

#[test]
fn conversations_come_newest_first_with_a_one_line_preview() {
    let mut state = talking();
    state.relate(friend(BIA, false));
    state.set_dms(vec![dm(20, ANA, Some(5)), dm(21, BIA, Some(8)), dm(22, 9, None)]);
    let long = Message { content: format!("a\n  b {}", "x".repeat(200)), ..msg(8, 21, ME) };
    state.page(cid(21), Page::Latest, vec![long]);
    let list = state.home().unwrap().conversations;
    assert_eq!(list.len(), 2, "a vazia não aparece");
    assert_eq!((list[0].person.name.as_str(), list[0].preview_mine), ("bia", true));
    assert!(list[0].preview.starts_with("a b xx"));
    assert_eq!(list[0].preview.chars().count(), 120);
    assert_eq!(list[0].at_ms, Some(at(8).timestamp_millis()));
    assert_eq!((list[1].preview.as_str(), list[1].preview_mine), ("msg 5", false));
    assert!(list[1].person.online);
    assert!(!list[0].person.online);
    state.logs.clear();
    let list = state.home().unwrap().conversations;
    assert_eq!((list[0].preview.as_str(), list[0].at_ms, list[0].unread), ("", None, 0));
}

#[test]
fn opening_a_chat_twice_keeps_one_conversation() {
    let mut state = talking();
    state.add_dm(dm(20, ANA, None));
    assert_eq!(state.dms, [dm(20, ANA, Some(5))]);
    state.add_dm(dm(21, BIA, None));
    assert_eq!(state.dms.len(), 2);
}

#[test]
fn only_friends_can_write_in_private() {
    let mut state = talking();
    let chat = state.chat(cid(20), at(0)).unwrap();
    assert_eq!((chat.title.as_str(), chat.blocked, chat.loaded), ("Ana", None, true));
    assert!(chat.person.unwrap().online);
    let rel = Relationship { user: user(ANA), relation: Relation::Outgoing, online: false };
    state.relate(rel);
    let chat = state.chat(cid(20), at(0)).unwrap();
    assert_eq!(chat.blocked.unwrap(), "Vocês precisam ser amigos para conversar.");
    assert_eq!(state.chat(cid(99), at(0)), None);
}

#[test]
fn what_is_not_for_now_changes_nothing() {
    let mut state = talking();
    let before = state.clone();
    for quiet in [
        ServerEvent::HeartbeatAck,
        ServerEvent::CallAccepted { channel_id: cid(20) },
        ServerEvent::CallEnded { channel_id: cid(20), reason: CallEndReason::HungUp },
        ServerEvent::Error { code: ErrorCode::Forbidden, message: "x".into() },
    ] {
        assert!(state.apply(quiet, at(0)).is_empty());
    }
    assert_eq!(state, before);
    let kinds = [MessageKind::CallMissed, MessageKind::CallEnded, MessageKind::Text];
    for (n, kind) in (6..).zip(kinds) {
        state.page(cid(20), Page::After, vec![Message { kind, ..msg(n, 20, ANA) }]);
    }
    let kinds: Vec<_> =
        state.chat(cid(20), at(0)).unwrap().messages[2..].iter().map(|m| m.kind).collect();
    assert_eq!(kinds, [Kind::Call, Kind::Call, Kind::Text]);
}

#[test]
fn messages_show_who_wrote_them_once_per_group() {
    let mut state = talking();
    let gone = Message { author: None, ..msg(7, 20, ANA) };
    state.page(cid(20), Page::After, vec![msg(6, 20, ANA), gone]);
    let chat = state.chat(cid(20), at(0)).unwrap();
    let rows: Vec<_> = chat
        .messages
        .iter()
        .map(|m| (m.author.as_str(), m.initials.as_str(), m.mine, m.starts_group))
        .collect();
    assert_eq!(
        rows,
        [
            ("Eu Mesmo", "EM", true, true),
            ("Ana", "A", false, true),
            ("Ana", "A", false, false),
            ("Conta apagada", "CA", false, true),
        ]
    );
    let authors: Vec<_> = chat.messages.iter().map(|m| m.author_id.clone()).collect();
    let (me, ana) = (Some(uid(ME).to_string()), Some(uid(ANA).to_string()));
    assert_eq!(authors, [me, ana.clone(), ana, None]);
    assert_eq!(chat.messages[0].id, mid(4).to_string());
    assert_eq!(chat.messages[0].at_ms, at(4).timestamp_millis());
}

// --- Servidores -----------------------------------------------------------------------------

#[test]
fn a_new_guild_is_followed_and_a_lost_one_leaves_nothing_behind() {
    let mut state = in_guild();
    state.page(cid(10), Page::Latest, vec![msg(5, 10, ANA)]);
    state.marks.arrived(cid(10), mid(5));
    state.draft(cid(10), "oi".into(), at(0));
    state.enqueue(cid(10), "oi".into(), at(0));
    let kept = state.enqueue(cid(20), "oi".into(), at(0));
    state.draft(cid(10), "oi".into(), at(0));

    let effects = state.set_guilds(vec![guild(1, BIA), guild(2, ME)]);
    assert_eq!(effects, [Effect::Subscribe(gid(2)), Effect::Channels(gid(2))]);
    assert!(state.logs.contains_key(&cid(10)));

    state.set_guilds(vec![guild(2, ME)]);
    assert!(state.guild_page(gid(1)).is_none());
    assert!(!state.channels.contains_key(&gid(1)) && !state.members.contains_key(&gid(1)));
    assert!(state.logs.is_empty() && !state.marks.is_unread(cid(10)) && state.drafts.is_empty());
    assert_eq!(state.outbox, [kept]);
}

#[test]
fn the_guild_page_lists_channels_in_order_and_people_by_role() {
    let mut state = in_guild();
    state.channels.insert(gid(1), vec![text(12, 1), voice(11, 1), text(10, 1)]);
    let list = state.members.get_mut(&gid(1)).unwrap();
    list[1].role = Role::Moderator;
    list.extend([9, 10, 11].map(member));
    for (n, relation) in
        [(ANA, Relation::Friend), (9, Relation::Incoming), (10, Relation::Outgoing)]
    {
        state.relate(Relationship { user: user(n), relation, online: false });
    }
    let page = state.guild_page(gid(1)).unwrap();
    assert_eq!((page.name.as_str(), page.mine, page.loaded), ("Turma 1", false, true));
    let names: Vec<_> = page.text.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["canal-10", "canal-12"]);
    assert_eq!(page.voice[0].id, cid(11).to_string());
    let people: Vec<_> = page
        .members
        .iter()
        .map(|m| (m.person.name.as_str(), m.role.as_deref(), m.friendship))
        .collect();
    assert_eq!(
        people,
        [
            ("Ana", Some("Moderador"), Friendship::Friend),
            ("bia", Some("Dono"), Friendship::Stranger),
            ("Eu Mesmo", None, Friendship::Myself),
            ("Outra", None, Friendship::Incoming),
            ("Outra", None, Friendship::Outgoing),
            ("Outra", None, Friendship::Stranger),
        ]
    );
    state.channels.clear();
    let page = state.guild_page(gid(1)).unwrap();
    assert!(!page.loaded);
    state.set_guilds(vec![guild(2, ME)]);
    assert!(state.guild_page(gid(2)).unwrap().mine);
}

#[test]
fn presence_and_voice_follow_the_events() {
    let mut state = in_guild();
    let presence =
        |n, status| ServerEvent::PresenceUpdate { guild_id: gid(1), user_id: uid(n), status };
    let online = |s: &State| {
        let page = s.guild_page(gid(1)).unwrap();
        page.members.into_iter().filter(|m| m.person.online).count()
    };
    assert!(state.apply(presence(ANA, PresenceStatus::Online), at(0)).is_empty());
    assert_eq!(online(&state), 1);
    state.apply(presence(ANA, PresenceStatus::Offline), at(0));
    assert_eq!(online(&state), 0);
    let effects = state.apply(presence(9, PresenceStatus::Online), at(0));
    assert_eq!(effects, [Effect::Members(gid(1))]);

    let in_room = |s: &State| s.guild_page(gid(1)).unwrap().voice[0].people.clone();
    state.apply(ServerEvent::VoiceStateUpdate(sits(BIA, Some(11))), at(0));
    assert!(state.apply(ServerEvent::VoiceStateUpdate(sits(ANA, Some(11))), at(0)).is_empty());
    assert_eq!(in_room(&state), ["Ana", "bia"]);
    state.apply(ServerEvent::VoiceStateUpdate(sits(ANA, Some(12))), at(0));
    assert_eq!(in_room(&state), ["bia"], "foi para outra sala");
    assert!(state.apply(ServerEvent::VoiceStateUpdate(sits(BIA, None)), at(0)).is_empty());
    assert!(in_room(&state).is_empty());
    let effects = state.apply(ServerEvent::VoiceStateUpdate(sits(9, Some(11))), at(0));
    assert_eq!(effects, [Effect::Members(gid(1))]);
    assert_eq!(in_room(&state), ["Alguém"]);
}

#[test]
fn a_timeout_or_a_restriction_closes_the_text_box() {
    let mut state = in_guild();
    let chat = |s: &State, secs| s.chat(cid(10), at(secs)).unwrap();
    assert_eq!((chat(&state, 0).title.as_str(), chat(&state, 0).blocked), ("canal-10", None));
    assert!(!chat(&state, 0).loaded && !chat(&state, 0).has_older);
    let update = |user, until| ServerEvent::GuildMemberUpdate {
        guild_id: gid(1),
        user_id: uid(user),
        role: Role::Moderator,
        timeout_until: until,
    };
    assert!(state.apply(update(ANA, Some(at(60))), at(0)).is_empty());
    assert_eq!(chat(&state, 0).blocked, None, "o castigo é da Ana");
    assert_eq!(state.members[&gid(1)][1].role, Role::Moderator);
    assert_eq!(state.apply(update(ME, Some(at(60))), at(0)), [Effect::Channels(gid(1))]);
    let silenced = "Você está silenciado neste grupo por enquanto.";
    assert_eq!(chat(&state, 59).blocked.as_deref(), Some(silenced));
    assert_eq!(chat(&state, 60).blocked, None);

    state.channels.get_mut(&gid(1)).unwrap()[1].can_send = false;
    let closed = "Você não pode escrever neste canal.";
    assert_eq!(chat(&state, 60).blocked.as_deref(), Some(closed));
    let changed = ServerEvent::ChannelPermissionsUpdate { guild_id: gid(1), channel_id: cid(10) };
    assert_eq!(state.apply(changed, at(0)), [Effect::Channels(gid(1))]);
}

#[test]
fn members_come_and_go() {
    let mut state = in_guild();
    let count = |s: &State| s.members[&gid(1)].len();
    let add = |n| ServerEvent::GuildMemberAdd { guild_id: gid(1), member: member(n) };
    state.apply(add(9), at(0));
    state.apply(add(9), at(0));
    assert_eq!(count(&state), 4, "o mesmo aviso duas vezes");
    let remove = |n| ServerEvent::GuildMemberRemove { guild_id: gid(1), user_id: uid(n) };
    assert!(state.apply(remove(9), at(0)).is_empty());
    assert_eq!(count(&state), 3);
    assert!(state.members[&gid(1)].iter().all(|m| m.user.id != uid(9)));
    let notice = Effect::Notice("Você não está mais no grupo Turma 1.".into());
    assert_eq!(state.apply(remove(ME), at(0)), [notice]);
    assert!(state.guilds.is_empty());
    assert!(state.apply(remove(ME), at(0)).is_empty(), "quem saiu pelo botão não é avisado");
}

#[test]
fn guild_changes_reach_the_list() {
    let mut state = in_guild();
    let renamed = Guild { name: "Nova".into(), ..guild(1, BIA) };
    assert!(state.apply(ServerEvent::GuildUpdate(renamed), at(0)).is_empty());
    let item = state.home().unwrap().guilds.remove(0);
    assert_eq!((item.name.as_str(), item.initials.as_str(), item.unread), ("Nova", "N", false));
    let effects = state.apply(ServerEvent::GuildUpdate(guild(1, ANA)), at(0));
    assert_eq!(effects, [Effect::Members(gid(1)), Effect::Channels(gid(1))]);
    assert!(state.apply(ServerEvent::GuildUpdate(guild(5, ANA)), at(0)).is_empty());
    assert_eq!(state.guilds.len(), 1);
    let notice = Effect::Notice("O grupo Turma 1 foi excluído pelo dono.".into());
    assert_eq!(state.apply(ServerEvent::GuildDelete { guild_id: gid(1) }, at(0)), [notice]);
    assert!(state.home().unwrap().guilds.is_empty());
}

#[test]
fn nobody_signed_in_has_nothing_to_show() {
    assert_eq!(State::default().home(), None);
}

#[test]
fn a_message_sent_before_the_first_page_stays_on_screen() {
    let mut state = signed_in();
    state.dms = vec![dm(20, 1, None)];
    let out = state.enqueue(cid(20), "oi".into(), at(10));
    state.sent(out.id, Message { content: "oi".into(), ..msg(10, 20, ME) });
    assert_eq!(texts(&state, 20), ["oi"]);
    assert!(state.chat(cid(20), at(10)).unwrap().has_older, "falta o que vem antes");
    // A página que já estava a caminho saiu do servidor antes dela.
    state.page(cid(20), Page::Latest, vec![msg(8, 20, 1), msg(9, 20, 1)]);
    assert_eq!(texts(&state, 20).len(), 3);
    assert_eq!(texts(&state, 20)[2], "oi");
}

#[test]
fn news_in_the_open_channel_before_its_first_page_asks_for_it_again() {
    let mut state = in_guild();
    let fresh = cid(777);
    state.channels.get_mut(&gid(1)).unwrap().push(text(777, 1));
    state.members.insert(gid(1), vec![member(ME), member(1)]);
    let news = |n| ServerEvent::MessageCreate(msg(n, 777, 1));
    assert_eq!(state.apply(news(30), at(0)), [], "fechado, busca ao abrir");
    state.open(Some(fresh));
    assert_eq!(state.apply(news(31), at(0)), [Effect::Latest(fresh)]);
    state.page(fresh, Page::Latest, vec![msg(30, 777, 1), msg(31, 777, 1)]);
    assert_eq!(state.apply(news(32), at(0)), []);
}

#[test]
fn a_message_from_a_chat_never_seen_reloads_the_chats_and_marks_no_channel() {
    let mut state = in_guild();
    assert_eq!(
        state.apply(ServerEvent::MessageCreate(msg(5, 999, ANA)), at(5)),
        [Effect::Dms],
        "é uma conversa nova, e não um canal"
    );
    assert!(!state.home().unwrap().guilds[0].unread);
}

// --- Perfil ---------------------------------------------------------------------------------

fn with_photo(n: u128, photo: u128) -> User {
    User { avatar: Some(AvatarId(uuid::Uuid::from_u128(photo))), ..user(n) }
}

fn photo(n: u128) -> Option<String> {
    Some(uuid::Uuid::from_u128(n).to_string())
}

#[test]
fn a_new_photo_and_status_reach_every_list() {
    let mut state = talking();
    state.connection = Some(Connection::Online);
    state.set_guilds(vec![guild(1, BIA)]);
    state.members.insert(gid(1), vec![member(ME), member(ANA), member(BIA)]);
    let ana = User {
        status: proto::profile::Status::Busy,
        display_name: "Ana Maria".into(),
        ..with_photo(ANA, 90)
    };
    assert_eq!(state.apply(ServerEvent::UserUpdate(ana), at(0)), []);
    let me = User { status: proto::profile::Status::Away, ..with_photo(ME, 91) };
    state.apply(ServerEvent::UserUpdate(me), at(0));

    let home = state.home().unwrap();
    assert_eq!((home.me.photo, home.me.status), (photo(91), Status::Away));
    for ana in [&home.friends[0], &home.conversations[0].person] {
        assert_eq!((&ana.photo, ana.status), (&photo(90), Status::Busy));
    }
    let chat = state.chat(cid(20), at(0)).unwrap();
    assert_eq!(chat.person.unwrap().photo, photo(90));
    let shown: Vec<_> = chat.messages.into_iter().map(|m| (m.author, m.photo)).collect();
    let mine = ("Eu Mesmo".to_owned(), photo(91));
    assert_eq!(shown, [mine, ("Ana Maria".to_owned(), photo(90))], "também nas mensagens antigas");
    state.enqueue(cid(20), "indo".into(), at(9));
    let sending = state.chat(cid(20), at(0)).unwrap().messages.pop().unwrap();
    assert_eq!(sending.photo, photo(91));

    let members = state.guild_page(gid(1)).unwrap().members;
    let photos: Vec<_> =
        members.iter().map(|m| (m.person.name.as_str(), &m.person.photo)).collect();
    assert_eq!(photos, [("Eu Mesmo", &photo(91)), ("Ana Maria", &photo(90)), ("bia", &None)]);
}

#[test]
fn who_left_the_guild_keeps_the_photo_of_the_last_message() {
    let mut state = in_guild();
    let from = |n, author| Message { author: Some(author), ..msg(n, 10, 7) };
    let page = vec![from(1, with_photo(7, 70)), from(2, with_photo(7, 71)), from(3, user(ANA))];
    state.page(cid(10), Page::Latest, page);
    state.apply(ServerEvent::UserUpdate(with_photo(ANA, 90)), at(0));
    let messages = state.chat(cid(10), at(0)).unwrap().messages;
    let shown: Vec<_> = messages.into_iter().map(|m| m.photo).collect();
    assert_eq!(shown, [photo(71), photo(71), photo(90)]);
}

/// O servidor manda a todos, até a você, que quem está invisível está offline.
#[test]
fn only_you_see_that_you_are_invisible() {
    let mut state = in_guild();
    state.connection = Some(Connection::Online);
    state.update_user(&User { status: proto::profile::Status::Invisible, ..user(ME) });
    // A lista chega de novo, com o que os outros veem.
    state.members.insert(gid(1), vec![member(ME), member(ANA)]);
    let page = state.guild_page(gid(1)).unwrap();
    let people: Vec<_> = page.members.iter().map(|m| (m.person.online, m.person.status)).collect();
    assert_eq!(people, [(true, Status::Invisible), (false, Status::Available)]);
    let card = state.card(uid(ME), None).unwrap();
    assert_eq!((card.person.online, card.person.status), (true, Status::Invisible));
    state.disconnected(Connection::Connecting);
    assert!(!state.card(uid(ME), None).unwrap().person.online);
    assert!(state.guild_page(gid(1)).unwrap().members.iter().all(|m| !m.person.online));
}

#[test]
fn the_card_knows_as_much_as_the_lists() {
    let mut state = in_guild();
    state.relate(friend(ANA, true));
    let card = |state: &State, n, guild| state.card(uid(n), guild).unwrap();
    let ana = card(&state, ANA, Some(gid(1)));
    assert!(ana.person.online && ana.seen);
    assert_eq!((ana.role, ana.friendship), (None, Friendship::Friend));

    let bia = card(&state, BIA, Some(gid(1)));
    assert!(!bia.person.online && bia.seen, "está num grupo com você, e offline");
    assert_eq!((bia.role.as_deref(), bia.friendship), (Some("Dono"), Friendship::Stranger));
    assert_eq!(card(&state, BIA, None).role, None, "aberto fora do grupo");
    state.online.insert(gid(1), [uid(BIA)].into());
    assert!(card(&state, BIA, None).person.online);

    let me = card(&state, ME, None);
    assert!(me.seen && me.friendship == Friendship::Myself);
    // De um desconhecido, só se sabe o que veio na mensagem.
    assert_eq!(state.card(uid(7), None), None);
    state.page(cid(10), Page::Latest, vec![msg(1, 10, 7)]);
    let other = card(&state, 7, Some(gid(1)));
    assert!(!other.seen && !other.person.online);
    state.relate(Relationship { relation: Relation::Incoming, ..friend(7, false) });
    let asking = card(&state, 7, None);
    assert_eq!((asking.seen, asking.friendship), (false, Friendship::Incoming));
}

#[test]
fn a_status_survives_the_trip_to_the_server_and_back() {
    for status in proto::profile::Status::ALL {
        assert_eq!(proto::profile::Status::from(Status::from(status)), status);
    }
    assert_eq!(Status::from(proto::profile::Status::Busy), Status::Busy);
}

// --- Editar e apagar ------------------------------------------------------------------------

fn edit(message: Message, text: &str) -> ServerEvent {
    let edited_at = Some(at(1000));
    ServerEvent::MessageUpdate(Message { content: text.into(), edited_at, ..message })
}

fn erase(n: u128, channel: u128) -> ServerEvent {
    ServerEvent::MessageDelete { channel_id: cid(channel), message_id: mid(n) }
}

#[test]
fn an_edit_changes_the_message_in_place_and_is_no_news() {
    let mut state = talking();
    assert_eq!(state.apply(edit(msg(5, 20, ANA), "melhor"), at(9)), []);
    let rows = state.chat(cid(20), at(9)).unwrap().messages;
    let seen: Vec<_> = rows.iter().map(|m| (m.text.as_str(), m.edited)).collect();
    assert_eq!(seen, [("msg 4", false), ("melhor", true)]);
    assert_eq!(unread(&state), 0);
    assert_eq!(state.home().unwrap().conversations[0].preview, "melhor");
    // De uma conversa que não está no celular, não há o que mudar.
    assert_eq!(state.apply(edit(msg(5, 21, ANA), "x"), at(9)), []);
}

#[test]
fn a_deleted_message_leaves_and_the_last_one_asks_what_is_left() {
    let mut state = talking();
    state.apply(ServerEvent::MessageCreate(msg(6, 20, ANA)), at(6));
    assert_eq!(unread(&state), 1);
    assert_eq!(state.apply(erase(4, 20), at(7)), [], "uma do meio");
    assert_eq!(texts(&state, 20), ["msg 5", "msg 6"]);
    assert_eq!(state.apply(erase(6, 20), at(7)), [Effect::Dms]);
    assert_eq!((texts(&state, 20), unread(&state)), (vec!["msg 5".to_owned()], 0));
    assert_eq!(state.set_dms(vec![dm(20, ANA, Some(5))]), [Effect::Reads]);
    assert_eq!(state.home().unwrap().conversations[0].preview, "msg 5");
}

#[test]
fn a_deleted_message_takes_the_dot_of_the_channel_with_it() {
    let mut state = in_guild();
    let dot = |s: &State| s.guild_page(gid(1)).unwrap().text[0].unread;
    for n in [5, 6] {
        state.apply(ServerEvent::MessageCreate(msg(n, 10, ANA)), at(0));
    }
    assert_eq!(state.apply(erase(5, 10), at(0)), []);
    assert!(dot(&state));
    assert_eq!(state.apply(erase(6, 10), at(0)), [Effect::Reads]);
    assert!(!dot(&state));
}

#[test]
fn only_your_own_texts_can_change_and_only_while_you_may() {
    let mut state = in_guild();
    let call = Message { kind: MessageKind::CallMissed, ..msg(3, 10, ME) };
    state.page(cid(10), Page::Latest, vec![msg(1, 10, ANA), msg(2, 10, ME), call]);
    state.enqueue(cid(10), "saindo".into(), at(0));
    let can = |s: &State, channel, secs| -> Vec<_> {
        let rows = s.chat(cid(channel), at(secs)).unwrap().messages;
        rows.iter().map(|m| (m.can_edit, m.can_delete)).collect()
    };
    const NO: (bool, bool) = (false, false);
    assert_eq!(can(&state, 10, 0), [NO, (true, true), NO, NO]);

    // De castigo, só apagar; sem a permissão do canal, nada. Não poder escrever não conta.
    state.members.get_mut(&gid(1)).unwrap()[0].timeout_until = Some(at(60));
    assert_eq!(can(&state, 10, 59)[1], (false, true));
    assert_eq!(can(&state, 10, 60)[1], (true, true));
    state.channels.get_mut(&gid(1)).unwrap()[1].can_send = false;
    assert_eq!(can(&state, 10, 60)[1], (true, true));
    state.channels.get_mut(&gid(1)).unwrap()[1].can_modify = false;
    assert_eq!(can(&state, 10, 60)[1], NO);

    let mut state = talking();
    assert_eq!(can(&state, 20, 0), [(true, true), NO]);
    state.relate(Relationship { relation: Relation::None, ..friend(ANA, true) });
    assert_eq!(can(&state, 20, 0), [(false, true), NO], "não são mais amigos");
}

#[test]
fn back_online_the_open_chat_is_fetched_again_and_the_others_when_opened() {
    let mut state = talking();
    state.dms.push(dm(21, BIA, Some(3)));
    state.page(cid(21), Page::Latest, vec![msg(2, 21, BIA), msg(3, 21, BIA)]);
    state.open(Some(cid(20)));
    let effects = state.connected();
    assert!(effects.contains(&Effect::Refresh(cid(20), Some(mid(5)))));
    assert!(!effects.contains(&Effect::After(cid(20), mid(5))));
    assert!(effects.contains(&Effect::After(cid(21), mid(3))));

    // Enquanto isso, apagaram a 4 e chegou a 6.
    state.apply(ServerEvent::MessageCreate(msg(6, 20, ANA)), at(6));
    state.page(cid(20), Page::Refresh(Some(mid(5))), vec![msg(5, 20, ANA)]);
    assert_eq!(texts(&state, 20), ["msg 5", "msg 6"]);
    assert!(!state.chat(cid(20), at(0)).unwrap().has_older);

    assert_eq!(state.open(Some(cid(21))), [Effect::Refresh(cid(21), Some(mid(3)))]);
    assert_eq!(state.open(Some(cid(21))), [], "uma vez por conexão");
    assert_eq!(state.open(None), []);
}

#[test]
fn a_full_refresh_says_there_is_more_and_confirms_what_was_sent() {
    let mut state = talking();
    state.enqueue(cid(20), "chegou?".into(), at(6));
    let mut page: Vec<_> = (10..109).map(|n| msg(n, 20, ANA)).collect();
    page.push(Message { content: "chegou?".into(), ..msg(109, 20, ME) });
    state.page(cid(20), Page::Refresh(Some(mid(5))), page);
    assert!(state.chat(cid(20), at(0)).unwrap().has_older);
    assert_eq!(
        texts(&state, 20).len(),
        100,
        "a fila se esvaziou, e o que ficou antes do buraco saiu"
    );
}

#[test]
fn a_last_message_deleted_while_offline_is_noticed_in_the_list() {
    let mut state = talking();
    let gone = Effect::Refresh(cid(20), Some(mid(5)));
    assert_eq!(state.set_dms(vec![dm(20, ANA, Some(4))]), [gone.clone(), Effect::Reads]);
    assert_eq!(state.set_dms(vec![dm(20, ANA, None)]), [gone, Effect::Reads]);
    assert_eq!(state.set_dms(vec![dm(20, ANA, Some(5))]), [Effect::Reads]);
    assert_eq!(state.set_dms(vec![dm(20, ANA, Some(6))]), [Effect::Reads], "a 6 vem depois");
}
