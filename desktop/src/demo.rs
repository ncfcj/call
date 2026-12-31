//! TEMPORÁRIO: o player dentro de uma janela do iced, para as capturas no Windows do GitHub.
use std::time::{Duration, Instant};

use iced::{
    Element, Length, Size, Subscription, Task,
    widget::{column, container, row, space, stack, text, text_input},
};
use proto::{MusicPlayer, QueueItem, TrackId, UserId, Video, music::VIDEO_MAX_MS};

use crate::{
    music::Now,
    youtube::{Event, Show, Viewer},
};

struct Demo {
    viewer: Viewer,
    typed: String,
    start: Instant,
    log: String,
}

#[derive(Debug, Clone)]
enum Message {
    Typed(String),
    Tick,
    Player(Event),
}

fn boot() -> (Demo, Task<Message>) {
    let item = QueueItem {
        id: 7,
        track_id: TrackId(uuid::Uuid::nil()),
        duration_ms: VIDEO_MAX_MS,
        user_id: UserId(uuid::Uuid::nil()),
        video: Some(Video { id: "M7lc1UVf-VE".into(), title: "Demonstração".into() }),
    };
    let player =
        MusicPlayer { items: vec![item], current: 7, playing: true, position_ms: 0, repeat: false };
    let now = Now::new(&player, Instant::now()).unwrap();
    let (viewer, task) = Viewer::open(Show { now, volume: 10 });
    let demo = Demo { viewer, typed: String::new(), start: Instant::now(), log: String::new() };
    (demo, Task::batch([task.map(Message::Player), iced::widget::operation::focus("campo")]))
}

fn update(demo: &mut Demo, message: Message) {
    match message {
        Message::Typed(typed) => {
            log::warn!("campo: {typed}");
            demo.typed = typed;
        }
        Message::Tick => {}
        Message::Player(event) => demo.log = format!("{event:?}"),
    }
}

fn view(demo: &Demo) -> Element<'_, Message> {
    let secs = demo.start.elapsed().as_secs();
    demo.viewer.cover(secs >= 60);
    let field = text_input("escreva", &demo.typed).id("campo").on_input(Message::Typed);
    let info = text(format!("{secs} s | {}", demo.log));
    let place = if secs < 45 {
        container(demo.viewer.slot(Size::new(480.0, 270.0))).padding(100)
    } else {
        container(column![space().height(Length::Fill), demo.viewer.slot(Size::new(244.0, 200.0))])
    };
    let page = column![row![field, info], place];
    let over = container(text("DIALOGO POR CIMA").size(60)).center(Length::Fill);
    stack![page].push((secs >= 60).then_some(over)).into()
}

pub fn run() -> iced::Result {
    iced::application(boot, update, view)
        .title("Call")
        .subscription(|_: &Demo| {
            Subscription::batch([
                iced::time::every(Duration::from_millis(500)).map(|_| Message::Tick)
            ])
        })
        .window(iced::window::Settings {
            size: Size::new(900.0, 600.0),
            position: iced::window::Position::Specific(iced::Point::ORIGIN),
            ..Default::default()
        })
        .run()
}
