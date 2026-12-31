//! O que fica no celular entre uma abertura e outra: as listas e as últimas mensagens de cada
//! conversa, para o app abrir na hora e sem rede. Fica na pasta privada do app, some ao sair da
//! conta e não vai para o backup do Google.

use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::Path,
};

use call_core::{MessageLog, ReadMarks};
use proto::{
    Channel, ChannelId, Dm, Guild, GuildId, Member, Message, MessageId, MessageImage, Relationship,
    User, UserId,
};
use serde::{Deserialize, Serialize};

use crate::{
    attached, pictures,
    state::{Outgoing, State},
};

/// Quantas mensagens de cada conversa ficam guardadas.
pub const KEPT: usize = 50;

/// Muda quando o formato deixa de ser lido pela versão nova; a antiga é descartada.
const VERSION: u32 = 1;

const FILE: &str = "estado.json";

#[derive(Serialize, Deserialize)]
struct Saved {
    version: u32,
    me: User,
    guilds: Vec<Guild>,
    channels: HashMap<GuildId, Vec<Channel>>,
    members: HashMap<GuildId, Vec<Member>>,
    friends: Vec<Relationship>,
    dms: Vec<Dm>,
    /// As últimas mensagens e se havia mais antigas.
    logs: HashMap<ChannelId, (Vec<Message>, bool)>,
    read: BTreeMap<ChannelId, MessageId>,
    /// Ausente num arquivo da primeira versão de teste.
    #[serde(default)]
    newest: BTreeMap<ChannelId, MessageId>,
    drafts: HashMap<ChannelId, String>,
    outbox: Vec<Outgoing>,
    synced: bool,
    /// Ausentes num arquivo da 0.1.0.
    #[serde(default)]
    volumes: HashMap<UserId, u32>,
    #[serde(default)]
    own_cleaning: bool,
    #[serde(default)]
    video_on_mobile: bool,
    /// Ausente num arquivo da 0.4.0.
    #[serde(default)]
    screen_volumes: HashMap<UserId, u32>,
    /// Ausente num arquivo da 0.4.1.
    #[serde(default)]
    attached: HashMap<ChannelId, Vec<MessageImage>>,
}

/// O texto a gravar, ou `None` sem ninguém na conta.
pub fn encode(state: &State) -> Option<String> {
    let logs = state.logs.iter().map(|(&channel, log)| {
        let all = log.messages();
        let start = all.len().saturating_sub(KEPT);
        (channel, (all[start..].to_vec(), log.has_older || start > 0))
    });
    let saved = Saved {
        version: VERSION,
        me: state.me.clone()?,
        guilds: state.guilds.clone(),
        channels: state.channels.clone(),
        members: state.members.clone(),
        friends: state.friends.clone(),
        dms: state.dms.clone(),
        logs: logs.collect(),
        read: state.marks.read().clone(),
        newest: state.marks.newest().clone(),
        drafts: state.drafts.clone(),
        outbox: state.outbox.clone(),
        synced: state.synced,
        volumes: state.volumes.clone(),
        screen_volumes: state.screen_volumes.clone(),
        own_cleaning: state.own_cleaning,
        video_on_mobile: state.video_on_mobile,
        attached: state.attached.clone(),
    };
    serde_json::to_string(&saved).ok()
}

/// Grava de uma vez: um corte no meio deixa o arquivo anterior inteiro.
pub fn write(dir: &Path, text: &str) -> io::Result<()> {
    let new = dir.join(format!("{FILE}.novo"));
    fs::write(&new, text)?;
    fs::rename(new, dir.join(FILE))
}

pub fn erase(dir: &Path) {
    pictures::erase(dir);
    attached::erase(dir);
    let _ = fs::remove_file(dir.join(FILE));
}

/// O estado da última vez. Um arquivo ausente, estragado ou de outro formato começa do zero: o
/// servidor tem tudo.
pub fn read(dir: &Path) -> Option<State> {
    let text = fs::read_to_string(dir.join(FILE)).ok()?;
    let saved: Saved = serde_json::from_str(&text).ok().filter(|s: &Saved| s.version == VERSION)?;
    let mut friends = saved.friends;
    let mut outbox = saved.outbox;
    // Ninguém sabe quem está online ainda, e o envio que estava no ar morreu com o app.
    friends.iter_mut().for_each(|f| f.online = false);
    outbox.iter_mut().for_each(|o| o.failed = true);
    Some(State {
        me: Some(saved.me),
        guilds: saved.guilds,
        channels: saved.channels,
        members: saved.members,
        friends,
        dms: saved.dms,
        logs: saved
            .logs
            .into_iter()
            .map(|(channel, (page, older))| (channel, MessageLog::from_latest(page, older)))
            .collect(),
        marks: ReadMarks::restore(saved.read, saved.newest),
        drafts: saved.drafts,
        outbox,
        synced: saved.synced,
        volumes: saved.volumes,
        screen_volumes: saved.screen_volumes,
        own_cleaning: saved.own_cleaning,
        video_on_mobile: saved.video_on_mobile,
        attached: saved.attached,
        ..State::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::fixtures::*;

    fn full() -> State {
        let mut state = signed_in();
        state.set_guilds(vec![guild(1, ME)]);
        state.channels.insert(gid(1), vec![text(10, 1)]);
        state.members.insert(gid(1), vec![member(ME)]);
        state.relate(friend(ANA, true));
        state.set_dms(vec![dm(20, ANA, Some(5))]);
        state.page(cid(20), crate::state::Page::Latest, vec![msg(5, 20, ANA)]);
        state.marks.arrived(cid(10), mid(9));
        state.marks.saw(cid(20), Some(mid(4)));
        state.synced = true;
        state.attach(cid(20), picture(1));
        state.enqueue(cid(20), "indo".into(), at(1));
        state.attach(cid(20), picture(2));
        state.drafts.insert(cid(20), "quase".into());
        state.set_volume(uid(ANA), 50);
        state.set_screen_volume(uid(ANA), 30);
        state
    }

    #[test]
    fn everything_comes_back_except_who_is_online() {
        let dir = tempfile::tempdir().unwrap();
        let state = full();
        write(dir.path(), &encode(&state).unwrap()).unwrap();
        let mut expected = state;
        expected.friends[0].online = false;
        expected.outbox[0].failed = true;
        assert_eq!(read(dir.path()), Some(expected));

        erase(dir.path());
        assert_eq!(read(dir.path()), None);
    }

    #[test]
    fn only_the_last_messages_stay_and_the_rest_is_still_on_the_server() {
        let dir = tempfile::tempdir().unwrap();
        let load = |count: u128| {
            let mut state = signed_in();
            let page = (1..=count).map(|n| msg(n, 20, ANA)).collect();
            state.logs.insert(cid(20), MessageLog::from_latest(page, false));
            write(dir.path(), &encode(&state).unwrap()).unwrap();
            read(dir.path()).unwrap().logs.remove(&cid(20)).unwrap()
        };
        let log = load(KEPT as u128);
        assert_eq!((log.messages().len(), log.has_older), (KEPT, false));
        let log = load(KEPT as u128 + 2);
        assert_eq!((log.messages().len(), log.has_older), (KEPT, true));
        assert_eq!(log.oldest_id(), Some(mid(3)));
    }

    #[test]
    fn a_broken_or_foreign_file_starts_over() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path()), None);
        write(dir.path(), "{").unwrap();
        assert_eq!(read(dir.path()), None);
        let text = encode(&full()).unwrap();
        write(dir.path(), &text.replacen(r#""version":1"#, r#""version":2"#, 1)).unwrap();
        assert_eq!(read(dir.path()), None);
        assert_eq!(encode(&State::default()), None, "sem conta, nada a guardar");
    }
}
