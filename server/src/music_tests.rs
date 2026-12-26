use std::collections::HashSet;

use uuid::Uuid;

use super::*;

const SEC: Duration = Duration::from_secs(1);
const LEAD: Duration = Duration::from_millis(500);

fn ana() -> UserId {
    UserId(Uuid::from_u128(1))
}

fn track(n: u128) -> TrackId {
    TrackId(Uuid::from_u128(n))
}

/// Faixas de 10 s, com estes números.
fn tracks(numbers: &[u128]) -> Vec<NewItem> {
    numbers
        .iter()
        .map(|n| NewItem { track_id: track(*n), duration_ms: 10_000, video: None })
        .collect()
}

/// Um player que começou a tocar `numbers` em `t0`; os ids dos itens começam em 1.
fn player(numbers: &[u128], t0: Instant) -> Player {
    Player::new(&tracks(numbers), ana(), t0).unwrap()
}

/// As faixas da fila, pelos números, e o id da atual.
fn queue(player: &Player) -> (Vec<u128>, u32) {
    let shot = player.snapshot(Instant::now());
    (shot.items.iter().map(|i| i.track_id.0.as_u128()).collect(), shot.current)
}

#[test]
fn a_track_waits_for_the_apps_and_then_runs_by_the_clock() {
    let t0 = Instant::now();
    assert!(Player::new(&[], ana(), t0).is_none());
    let p = player(&[7, 8], t0);
    let shot = p.snapshot(t0);
    assert_eq!((shot.current, shot.playing, shot.repeat), (1, true, false));
    assert_eq!(shot.position_ms, -500, "ainda não começou");
    assert_eq!(p.position_ms(t0 + LEAD + SEC * 3), 3000);
    assert_eq!(p.position_ms(t0 + SEC * 60), 10_000, "não passa do fim");
    assert_eq!(p.ends_at(), Some(t0 + LEAD + SEC * 10));
}

#[test]
fn pausing_holds_the_point_and_playing_continues_from_it() {
    let t0 = Instant::now();
    let mut p = player(&[7], t0);
    let paused = t0 + LEAD + SEC * 4;
    assert_eq!(p.play(paused), Outcome::Same, "já estava tocando");
    assert_eq!(p.pause(paused), Outcome::Changed);
    assert_eq!(p.pause(paused + SEC), Outcome::Same);
    assert_eq!(p.position_ms(paused + SEC * 100), 4000);
    assert_eq!(p.ends_at(), None);

    let back = paused + SEC * 100;
    assert_eq!(p.play(back), Outcome::Changed);
    assert_eq!(p.position_ms(back + SEC), 5000);
    assert_eq!(p.ends_at(), Some(back + SEC * 6));
}

#[test]
fn pausing_before_the_start_holds_the_first_note() {
    let t0 = Instant::now();
    let mut p = player(&[7], t0);
    p.pause(t0);
    assert_eq!(p.position_ms(t0 + SEC), 0);
}

#[test]
fn seeking_moves_the_point_without_changing_play_or_pause() {
    let t0 = Instant::now();
    let mut p = player(&[7], t0);
    p.seek(6000, t0 + SEC * 2);
    assert_eq!(p.position_ms(t0 + SEC * 3), 7000);
    p.pause(t0 + SEC * 3);
    p.seek(2000, t0 + SEC * 4);
    assert_eq!((p.position_ms(t0 + SEC * 9), p.ends_at()), (2000, None));
    p.seek(99_000, t0 + SEC * 4);
    assert_eq!(p.position_ms(t0 + SEC * 4), 10_000, "não passa do fim");
}

#[test]
fn next_walks_the_queue_until_it_ends_or_repeats() {
    let t0 = Instant::now();
    let mut p = player(&[7, 8], t0);
    assert_eq!(p.next(2, t0), Outcome::Same, "outra pessoa já tinha pulado");
    assert_eq!(p.next(1, t0 + SEC), Outcome::Changed);
    assert_eq!((queue(&p).1, p.position_ms(t0 + SEC)), (2, -500), "do começo");
    assert_eq!(p.set_repeat(true), Outcome::Changed);
    assert_eq!(p.set_repeat(true), Outcome::Same);
    assert_eq!(p.next(2, t0), Outcome::Changed);
    assert_eq!(queue(&p), (vec![7, 8], 1), "deu a volta");
    p.set_repeat(false);
    p.next(1, t0);
    assert_eq!(p.next(2, t0), Outcome::Ended);
}

#[test]
fn previous_restarts_the_track_or_goes_back_near_its_start() {
    let t0 = Instant::now();
    let mut p = player(&[7, 8], t0);
    p.next(1, t0);
    let late = t0 + LEAD + Duration::from_millis(3001);
    assert_eq!(p.previous(1, late), Outcome::Same, "não é mais a atual");
    assert_eq!(p.previous(2, late), Outcome::Changed);
    assert_eq!((queue(&p).1, p.position_ms(late)), (2, -500), "voltou ao começo da mesma");
    p.previous(2, late + LEAD + SEC * 3);
    assert_eq!(queue(&p).1, 1, "logo no começo, vai à anterior");
    p.previous(1, late + LEAD + SEC * 3);
    assert_eq!(queue(&p).1, 1, "não há anterior à primeira");
}

#[test]
fn jumping_plays_the_chosen_item() {
    let t0 = Instant::now();
    let mut p = player(&[7, 8, 9], t0);
    p.pause(t0);
    assert_eq!(p.jump(3, t0), Outcome::Changed);
    assert_eq!((queue(&p).1, p.ends_at()), (3, Some(t0 + LEAD + SEC * 10)));
    assert_eq!(p.jump(99, t0), Outcome::Same);
}

#[test]
fn removing_keeps_the_current_or_passes_to_the_next() {
    let t0 = Instant::now();
    let mut p = player(&[7, 8, 9, 10], t0);
    p.jump(2, t0);
    assert_eq!(p.remove(99, t0), Outcome::Same);
    assert_eq!(p.remove(1, t0 + SEC), Outcome::Changed);
    assert_eq!(queue(&p), (vec![8, 9, 10], 2), "a atual continua");
    assert_eq!(p.position_ms(t0 + SEC), 500, "e sem voltar ao começo");
    assert_eq!(p.remove(3, t0 + SEC), Outcome::Changed);
    assert_eq!(queue(&p), (vec![8, 10], 2));

    assert_eq!(p.remove(2, t0 + SEC), Outcome::Changed);
    assert_eq!((queue(&p), p.position_ms(t0 + SEC)), ((vec![10], 4), -500));
    assert_eq!(p.remove(4, t0 + SEC), Outcome::Ended, "era a última");
}

#[test]
fn removing_the_current_while_paused_stays_paused() {
    let t0 = Instant::now();
    let mut p = player(&[7, 8], t0);
    p.set_repeat(true);
    p.jump(2, t0);
    p.pause(t0 + SEC * 2);
    assert_eq!(p.remove(2, t0 + SEC * 2), Outcome::Changed);
    assert_eq!(queue(&p), (vec![7], 1), "repetindo, volta à primeira");
    assert_eq!((p.position_ms(t0 + SEC * 5), p.ends_at()), (0, None));
    assert_eq!(p.remove(1, t0), Outcome::Ended, "sobrou nada, mesmo repetindo");
}

#[test]
fn a_deleted_track_leaves_the_queue_every_time_it_appears() {
    let t0 = Instant::now();
    let mut p = player(&[7, 8, 7, 9], t0);
    assert_eq!(p.remove_track(track(5), t0), Outcome::Same);
    assert_eq!(p.remove_track(track(7), t0), Outcome::Changed);
    assert_eq!(queue(&p), (vec![8, 9], 2));
    p.remove_track(track(9), t0);
    assert_eq!(p.remove_track(track(8), t0), Outcome::Ended);
}

#[test]
fn shuffling_moves_only_what_is_still_to_play() {
    let t0 = Instant::now();
    let all: Vec<u128> = (1..=40).collect();
    let mut p = player(&all, t0);
    p.jump(10, t0);
    assert_eq!(p.shuffle(), Outcome::Changed);
    let (after, current) = queue(&p);
    assert_eq!((&after[..10], current), (&all[..10], 10), "o que tocou e o atual não mudam");
    assert_ne!(after, all, "30 faixas na mesma ordem: 1 em 30!");
    assert_eq!(after.iter().collect::<HashSet<_>>().len(), 40, "nenhuma some nem repete");
    p.jump(p.items[38].id, t0);
    assert_eq!(p.shuffle(), Outcome::Same, "só falta uma");
    p.jump(p.items[37].id, t0);
    assert_eq!(p.shuffle(), Outcome::Changed, "faltam duas");
}

#[test]
fn a_full_queue_makes_room_with_what_already_played() {
    let t0 = Instant::now();
    let all: Vec<u128> = (1..=MAX_QUEUE as u128).collect();
    let mut p = player(&all[..99], t0);
    assert_eq!(p.add(&tracks(&[500, 501]), ana()), Outcome::Changed);
    assert_eq!(p.items.len(), MAX_QUEUE, "a primeira coube, a segunda não");
    assert_eq!(p.add(&tracks(&[502]), ana()), Outcome::Same);

    p.jump(3, t0);
    p.set_repeat(true);
    assert_eq!(p.add(&tracks(&[502]), ana()), Outcome::Same, "repetindo, o que tocou ainda volta");
    p.set_repeat(false);
    assert_eq!(p.add(&tracks(&[502]), ana()), Outcome::Changed);
    let (now, current) = queue(&p);
    assert_eq!((now[0], now[99], current), (2, 502, 3), "saiu só a mais antiga");
}

fn setup(numbers: &[u128]) -> (Players, Hub, GuildId, ChannelId) {
    let (players, hub) = (Players::default(), Hub::new());
    let (guild, channel) = (GuildId(Uuid::from_u128(50)), ChannelId(Uuid::from_u128(60)));
    assert!(players.add(&hub, guild, channel, ana(), &tracks(numbers)));
    (players, hub, guild, channel)
}

fn current(players: &Players, guild: GuildId) -> Option<u32> {
    players.guild(guild).first().map(|room| room.player.as_ref().unwrap().current)
}

#[test]
fn the_clock_moves_the_queue_and_ends_it() {
    let (players, hub, guild, _) = setup(&[7, 8]);
    let soon = Instant::now();
    let end = players.tick(&hub, soon, |_| true).unwrap();
    assert!(end > soon + SEC * 10 && end <= soon + LEAD + SEC * 10);
    assert_eq!(current(&players, guild), Some(1), "ainda não acabou");

    assert_eq!(players.tick(&hub, end, |_| true), Some(end + LEAD + SEC * 10));
    assert_eq!(current(&players, guild), Some(2));
    assert_eq!(players.tick(&hub, end + SEC * 20, |_| true), None);
    assert_eq!(current(&players, guild), None);
}

#[test]
fn an_empty_room_ends_the_player_with_the_track() {
    let (players, hub, guild, channel) = setup(&[7, 8]);
    let end = players.tick(&hub, Instant::now(), |_| false).unwrap();
    assert_eq!(current(&players, guild), Some(1), "quem caiu e voltou continua a mesma faixa");
    let empty = |id| {
        assert_eq!(id, channel);
        false
    };
    assert_eq!(players.tick(&hub, end, empty), None);
    assert_eq!(current(&players, guild), None);
}

#[test]
fn each_guild_only_touches_its_own_rooms() {
    let (players, hub, guild, channel) = setup(&[7]);
    let (other, room) = (GuildId(Uuid::from_u128(51)), ChannelId(Uuid::from_u128(61)));
    players.add(&hub, other, room, ana(), &tracks(&[7]));

    players.forget_track(&hub, guild, track(7));
    assert_eq!((current(&players, guild), current(&players, other)), (None, Some(1)));
    players.clear_guild(guild);
    assert_eq!(current(&players, other), Some(1));
    players.clear_channel(channel);
    assert_eq!(current(&players, other), Some(1));
    players.clear_channel(room);
    assert_eq!(current(&players, other), None);
    players.add(&hub, other, room, ana(), &tracks(&[7]));
    players.clear_guild(other);
    assert_eq!(current(&players, other), None);
}

#[test]
fn a_video_runs_until_the_length_an_app_tells() {
    let t0 = Instant::now();
    let video = Video { id: "aB3-_678901".into(), title: "Clipe".into() };
    let mut p = Player::new(&[NewItem::video(video.clone())], ana(), t0).unwrap();
    p.add(&tracks(&[7]), ana());
    let far = Duration::from_millis(u64::from(VIDEO_MAX_MS));
    assert_eq!(p.snapshot(t0).items[0].video, Some(video));
    assert_eq!(p.ends_at(), Some(t0 + LEAD + far), "ninguém abriu ainda");

    assert_eq!(p.video_length(2, 9_000), Outcome::Same, "não é o atual");
    assert_eq!(p.video_length(1, 0), Outcome::Same);
    assert_eq!(p.video_length(1, 15_000), Outcome::Changed, "a de um anúncio");
    assert_eq!(p.video_length(1, 200_000), Outcome::Changed);
    assert_eq!(p.video_length(1, 200_000), Outcome::Same);
    assert_eq!(p.video_length(1, 15_000), Outcome::Same, "a maior fica");
    assert_eq!(p.ends_at(), Some(t0 + LEAD + SEC * 200));

    p.next(1, t0);
    assert_eq!(p.video_length(2, 99_000), Outcome::Same, "a faixa tem a duração do arquivo");
}
