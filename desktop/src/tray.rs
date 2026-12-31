//! O ícone do Call ao lado do relógio do Windows, com o menu do botão direito, e a janela que vai
//! para lá e volta. Fora do Windows não há ícone.

use iced::{
    Subscription, Task,
    futures::{SinkExt, StreamExt, channel::mpsc},
    window,
};

use crate::single;

#[cfg(windows)]
pub use platform::Tray;

/// O Windows 11 esconde todo ícone novo, e o app não tem como mudar isso: só a pessoa.
pub const FIND_ICON: &str = "Não achou o ícone? O Windows pode ter escondido. Nas Configurações do \
    Windows, em Personalização > Barra de tarefas > Outros ícones da bandeja do sistema, ligue o Call.";

/// O que a pessoa pediu pelo ícone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Action {
    /// Trazer a janela: o clique no ícone, o item do menu ou abrir o Call de novo.
    Open,
    SignOut,
    Quit,
}

/// O que o ícone mostra.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Status {
    /// O nome de usuário de quem entrou.
    pub user: Option<String>,
    /// As mensagens privadas não lidas.
    pub unread: usize,
}

/// Os pedidos feitos pelo ícone e por quem abre o Call de novo.
pub fn events() -> Subscription<Action> {
    Subscription::run(|| {
        iced::stream::channel(8, async |mut out| {
            let (tell, mut told) = mpsc::unbounded();
            #[cfg(windows)]
            platform::listen(&tell);
            single::listen(move || {
                let _ = tell.unbounded_send(Action::Open);
            });
            while let Some(action) = told.next().await {
                if out.send(action).await.is_err() {
                    return;
                }
            }
        })
    })
}

/// Esconde a janela: o Call segue aberto, só com o ícone.
pub fn hide<T: Send + 'static>() -> Task<T> {
    window::oldest().and_then(|id| window::set_mode(id, window::Mode::Hidden))
}

/// Traz a janela para a frente, no tamanho em que ela estava.
pub fn show<T: Send + 'static>() -> Task<T> {
    window::oldest()
        .and_then(|id| unhide(id).chain(window::minimize(id, false)).chain(window::gain_focus(id)))
}

/// Mostra a janela se ela estiver escondida; em tela cheia ou maximizada, continua assim.
pub fn unhide<T: Send + 'static>(id: window::Id) -> Task<T> {
    window::mode(id).then(move |mode| match mode {
        window::Mode::Hidden => window::set_mode(id, window::Mode::Windowed),
        _ => Task::none(),
    })
}

/// A dica do mouse.
#[cfg(any(windows, test))]
fn tooltip(status: &Status) -> String {
    let mut tip = "Call".to_owned();
    if let Some(user) = &status.user {
        tip.push_str(&format!(" (@{user})"));
    }
    match status.unread {
        0 => {}
        1 => tip.push_str("\n1 mensagem privada não lida"),
        n => tip.push_str(&format!("\n{n} mensagens privadas não lidas")),
    }
    tip
}

/// O ícone do Call em `side` pixels, em RGBA, com o ponto vermelho no canto se houver não lidas.
#[cfg(any(windows, test))]
fn icon_pixels(side: u32, dot: bool) -> Vec<u8> {
    use image::{RgbaImage, imageops};
    // Até 24 px as barras do desenho grande se misturam.
    let svg = if side <= 24 {
        include_str!("../assets/icon-small.svg")
    } else {
        include_str!("../assets/icon.svg")
    };
    let mut icon = RgbaImage::from_raw(side, side, crate::taskbar::svg_pixels(svg, side))
        .expect("o ícone tem o lado pedido");
    if dot {
        // Pequeno demais para o número, que fica na dica.
        let small = side * 5 / 8;
        let dot = RgbaImage::from_raw(small, small, crate::taskbar::dot_pixels(small, None))
            .expect("o ponto tem o lado pedido");
        let corner = i64::from(side - small);
        imageops::overlay(&mut icon, &dot, corner, corner);
    }
    icon.into_raw()
}

/// Sem ícone fora do Windows.
#[cfg(not(windows))]
pub struct Tray;

#[cfg(not(windows))]
impl Tray {
    pub fn new() -> Option<Self> {
        None
    }

    pub fn set(&mut self, _: Status) {}
}

#[cfg(windows)]
mod platform {
    use iced::futures::channel::mpsc::UnboundedSender;
    use tray_icon::{
        Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
        menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    };

    use super::{Action, Status, icon_pixels, tooltip};

    const OPEN: &str = "abrir";
    const SIGN_OUT: &str = "sair-da-conta";
    const QUIT: &str = "fechar";

    /// O ícone. Some ao ser solto; se o processo terminar antes, sobra um fantasma até o mouse
    /// passar por ele.
    pub struct Tray {
        icon: TrayIcon,
        menu: Menu,
        /// No menu só com a conta aberta.
        sign_out: MenuItem,
        shown: Status,
    }

    impl Tray {
        /// Chame na thread da janela, que é a que recebe os cliques. Sem o ícone, o app segue.
        pub fn new() -> Option<Self> {
            Self::build()
                .inspect_err(|err| log::warn!("ícone ao lado do relógio: não apareceu ({err})"))
                .ok()
        }

        fn build() -> Result<Self, Box<dyn std::error::Error>> {
            let shown = Status::default();
            let sign_out = MenuItem::with_id(SIGN_OUT, "Sair da conta", true, None);
            let menu = Menu::with_items(&[
                &MenuItem::with_id(OPEN, "Abrir o Call", true, None),
                &PredefinedMenuItem::separator(),
                &MenuItem::with_id(QUIT, "Fechar o Call", true, None),
            ])?;
            let icon = TrayIconBuilder::new()
                .with_menu(Box::new(menu.clone()))
                .with_menu_on_left_click(false)
                .with_tooltip(tooltip(&shown))
                .with_icon(icon(false)?)
                .build()?;
            Ok(Self { icon, menu, sign_out, shown })
        }

        /// Troca o que o ícone mostra, se mudou.
        pub fn set(&mut self, status: Status) {
            if status == self.shown {
                return;
            }
            if let Err(err) = self.update(&status) {
                log::warn!("ícone ao lado do relógio: não atualizei ({err})");
            }
            self.shown = status;
        }

        fn update(&self, status: &Status) -> Result<(), Box<dyn std::error::Error>> {
            // Entra e sai do menu: o `set_enabled` desta versão desliga o item sem o apagar.
            match (self.shown.user.is_some(), status.user.is_some()) {
                (false, true) => self.menu.insert(&self.sign_out, 1)?,
                (true, false) => self.menu.remove(&self.sign_out)?,
                _ => {}
            }
            let dot = status.unread > 0;
            if dot != (self.shown.unread > 0) {
                self.icon.set_icon(Some(icon(dot)?))?;
            }
            self.icon.set_tooltip(Some(tooltip(status)))?;
            Ok(())
        }
    }

    /// O ícone já no tamanho da escala da tela, sem o Windows esticar.
    #[allow(unsafe_code, reason = "o tamanho do ícone pequeno só existe como Win32")]
    fn icon(dot: bool) -> Result<Icon, tray_icon::BadIcon> {
        use windows::Win32::UI::{
            HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi},
            WindowsAndMessaging::SM_CXSMICON,
        };
        let side = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()) };
        let side = side.max(16).cast_unsigned();
        Icon::from_rgba(icon_pixels(side, dot), side, side)
    }

    /// Manda para `tell` os cliques no ícone e no menu.
    pub fn listen(tell: &UnboundedSender<Action>) {
        let clicks = tell.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = clicks.unbounded_send(Action::Open);
            }
        }));
        let items = tell.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let action = match event.id.as_ref() {
                OPEN => Action::Open,
                SIGN_OUT => Action::SignOut,
                QUIT => Action::Quit,
                _ => return,
            };
            let _ = items.unbounded_send(action);
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tooltip_tells_who_is_in_and_what_is_unread() {
        let tip =
            |user: Option<&str>, unread| tooltip(&Status { user: user.map(str::to_owned), unread });
        assert_eq!(tip(None, 0), "Call");
        assert_eq!(tip(Some("ana"), 0), "Call (@ana)");
        assert_eq!(tip(Some("ana"), 1), "Call (@ana)\n1 mensagem privada não lida");
        assert_eq!(tip(Some("ana"), 12), "Call (@ana)\n12 mensagens privadas não lidas");
    }

    #[test]
    fn unread_messages_put_a_red_dot_on_the_corner_of_the_icon() {
        // Os tamanhos do ícone pequeno em 100%, 125%, 150% e 200%.
        for side in [16, 20, 24, 32] {
            let (plain, dotted) = (icon_pixels(side, false), icon_pixels(side, true));
            assert_eq!(plain.len(), (side * side * 4) as usize);
            let pixel = |pixels: &[u8], x: u32, y: u32| {
                let at = ((y * side + x) * 4) as usize;
                [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
            };
            let center = side - side * 5 / 16;
            assert_eq!(pixel(&dotted, center, center), [0xF2, 0x3F, 0x43, 0xFF]);
            assert_ne!(pixel(&plain, center, center), [0xF2, 0x3F, 0x43, 0xFF]);
            assert_eq!(pixel(&dotted, side / 4, side / 4), pixel(&plain, side / 4, side / 4));
        }
    }

    #[test]
    fn the_smallest_icon_has_sharp_bars() {
        let pixels = icon_pixels(16, false);
        let row = |x: usize| &pixels[(8 * 16 + x) * 4..][..4];
        // As duas barras inteiras do C e os vãos dos lados, sem meio-tom.
        for x in [2, 3, 5, 6] {
            assert_eq!(row(x), [0xE8, 0x74, 0x3B, 0xFF], "coluna {x}");
        }
        for x in [1, 4, 7] {
            assert_eq!(row(x), [0x17, 0x15, 0x13, 0xFF], "coluna {x}");
        }
    }
}
