//! A tela de entrada: entrar, criar a conta, confirmar o código que foi para o e-mail e trocar a
//! senha esquecida. Quem entra numa conta de antes do e-mail também passa por aqui para pôr o seu.

use std::time::Instant;

use api_client::{ApiClient, ApiError, ApiResult, Entry};
use call_core::ui::{clean_code, resend_wait};
use iced::{
    Element, Length, Task,
    widget::{Column, button, center, column, container, row, text, text_input},
};
use proto::{
    ChangeEmailRequest, CodeSent, ErrorCode, ForgotPasswordRequest, LoginRequest, RegisterRequest,
    ResendCodeRequest, ResetPasswordRequest, User, VerifyCodeRequest,
    auth::{CODE_LEN, RESET_CODE_LEN},
};

use crate::{chat, theme};

/// O campo que recebe o foco quando a tela muda.
const FIRST_FIELD: &str = "primeiro-campo-da-entrada";

/// O que a pessoa está fazendo. Com um código a caminho, a tela pede o código disto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Login,
    Register,
    /// Esqueceu a senha.
    Forgot,
    /// Já entrou, e a conta não tem e-mail.
    Email,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// O nome de login, privado. Ao entrar, também serve o e-mail.
    Login,
    /// O nome público (`@nome`), só no cadastro.
    Username,
    DisplayName,
    Email,
    /// Na senha esquecida, a nova.
    Password,
    Code,
}

#[derive(Default)]
struct Form {
    login: String,
    username: String,
    display_name: String,
    email: String,
    password: String,
    code: String,
}

/// Um código mandado, e quando foi o último envio.
struct Sent {
    code: CodeSent,
    at: Instant,
}

pub struct Entrance {
    step: Step,
    sent: Option<Sent>,
    form: Form,
    busy: bool,
    error: Option<String>,
    /// Quem já entrou, no [`Step::Email`].
    user: Option<User>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Go(Step),
    Edit(Field, String),
    Submit,
    /// Sai da tela do código, para corrigir o que foi preenchido.
    Back,
    Resend,
    SignOut,
    /// Redesenha a contagem para pedir outro código.
    Tick,
    Replied(Result<Reply, Failure>),
}

#[derive(Debug, Clone)]
pub enum Reply {
    /// A sessão está aberta.
    In(User),
    Code(CodeSent),
    Resent,
    EmailSet,
}

#[derive(Debug, Clone)]
pub struct Failure {
    text: String,
    /// O código está errado: o campo se esvazia para o próximo.
    wrong_code: bool,
    /// A API não reconhece mais a sessão (ou a senha, ao entrar).
    unauthorized: bool,
}

impl From<ApiError> for Failure {
    fn from(err: ApiError) -> Self {
        let code = if let ApiError::Api { body, .. } = &err { Some(body.code) } else { None };
        Self {
            wrong_code: code == Some(ErrorCode::InvalidCode),
            unauthorized: err.is_unauthorized(),
            text: err.to_string(),
        }
    }
}

/// O que o app faz depois de um [`Entrance::update`].
pub enum Next {
    Stay(Task<Msg>),
    Enter(User),
    SignOut,
}

impl Entrance {
    pub fn new(error: Option<String>) -> Self {
        Self {
            step: Step::Login,
            sent: None,
            form: Form::default(),
            busy: false,
            error,
            user: None,
        }
    }

    /// `user` já entrou, e falta o e-mail da conta.
    pub fn email(user: User) -> Self {
        Self { step: Step::Email, user: Some(user), ..Self::new(None) }
    }

    /// Há uma contagem na tela.
    pub fn is_counting(&self) -> bool {
        self.resend_wait().is_some()
    }

    fn resend_wait(&self) -> Option<u64> {
        resend_wait(self.sent.as_ref()?.at.elapsed().as_secs())
    }

    fn code_len(&self) -> usize {
        if self.step == Step::Forgot { RESET_CODE_LEN } else { CODE_LEN }
    }

    pub fn update(&mut self, api: &ApiClient, msg: Msg) -> Next {
        match msg {
            Msg::Edit(Field::Code, typed) => {
                let code = clean_code(&typed, self.code_len());
                let complete = code.len() == self.code_len() && code != self.form.code;
                self.form.code = code;
                // Com a senha nova na mesma tela, quem termina é o botão.
                if complete && self.step != Step::Forgot {
                    return Next::Stay(self.submit(api));
                }
            }
            Msg::Edit(field, typed) => *self.form.value(field) = typed,
            Msg::Tick => {}
            Msg::Replied(reply) => {
                self.busy = false;
                return self.replied(reply);
            }
            // Um pedido por vez: a resposta de um que ficou para trás levaria à tela errada.
            _ if self.busy => {}
            Msg::Go(step) => {
                self.step = step;
                self.sent = None;
                self.error = None;
                self.form.password.clear();
                return Next::Stay(focus());
            }
            Msg::Back => {
                self.sent = None;
                self.error = None;
                return Next::Stay(focus());
            }
            Msg::Submit => return Next::Stay(self.submit(api)),
            Msg::Resend => {
                if let Some(sent) = self.sent.as_ref().filter(|_| self.resend_wait().is_none()) {
                    let req = ResendCodeRequest { challenge: sent.code.challenge };
                    let api = api.clone();
                    return Next::Stay(
                        self.ask(
                            async move { api.resend_code(&req).await.map(|()| Reply::Resent) },
                        ),
                    );
                }
            }
            Msg::SignOut => return Next::SignOut,
        }
        Next::Stay(Task::none())
    }

    fn replied(&mut self, reply: Result<Reply, Failure>) -> Next {
        match reply {
            Ok(Reply::In(user)) => return Next::Enter(user),
            Ok(Reply::EmailSet) => {
                if let Some(user) = self.user.take() {
                    return Next::Enter(user);
                }
            }
            Ok(Reply::Code(code)) => {
                self.sent = Some(Sent { code, at: Instant::now() });
                self.form.code.clear();
                if self.step == Step::Forgot {
                    self.form.password.clear();
                }
                return Next::Stay(focus());
            }
            Ok(Reply::Resent) => {
                if let Some(sent) = &mut self.sent {
                    sent.at = Instant::now();
                }
                self.form.code.clear();
                return Next::Stay(focus());
            }
            Err(failure) if failure.unauthorized && self.step == Step::Email => {
                *self = Self::new(Some("A sua sessão acabou. Entre de novo.".to_owned()));
            }
            Err(failure) => {
                if failure.wrong_code {
                    self.form.code.clear();
                }
                self.error = Some(failure.text);
            }
        }
        Next::Stay(Task::none())
    }

    fn submit(&mut self, api: &ApiClient) -> Task<Msg> {
        if self.busy {
            return Task::none();
        }
        let api = api.clone();
        let form = &self.form;
        let (login, password) = (form.login.trim().to_owned(), form.password.clone());
        if let Some(sent) = &self.sent {
            let (challenge, code) = (sent.code.challenge, form.code.clone());
            let step = self.step;
            return self.ask(async move {
                let verify = VerifyCodeRequest { challenge, code };
                match step {
                    Step::Login | Step::Register => api.verify(&verify).await.map(Reply::In),
                    Step::Forgot => {
                        let VerifyCodeRequest { challenge, code } = verify;
                        let req = ResetPasswordRequest { challenge, code, password };
                        api.reset_password(&req).await.map(Reply::In)
                    }
                    Step::Email => api.verify_email(&verify).await.map(|_| Reply::EmailSet),
                }
            });
        }
        let entry = |entry| match entry {
            Entry::Open(user) => Reply::In(user),
            Entry::Code(code) => Reply::Code(code),
        };
        let email = form.email.trim().to_owned();
        match self.step {
            Step::Login => {
                let req = LoginRequest { login, password, two_factor: true };
                self.ask(async move { api.login(&req).await.map(entry) })
            }
            Step::Register => {
                let req = RegisterRequest {
                    login,
                    username: form.username.trim().to_owned(),
                    display_name: form.display_name.trim().to_owned(),
                    password,
                    email,
                };
                self.ask(async move { api.register(&req).await.map(entry) })
            }
            Step::Forgot => {
                let req = ForgotPasswordRequest { login };
                self.ask(async move { api.forgot_password(&req).await.map(Reply::Code) })
            }
            Step::Email => {
                let req = ChangeEmailRequest { email, password: String::new() };
                self.ask(async move { api.change_email(&req).await.map(Reply::Code) })
            }
        }
    }

    fn ask(
        &mut self,
        request: impl Future<Output = ApiResult<Reply>> + Send + 'static,
    ) -> Task<Msg> {
        self.busy = true;
        self.error = None;
        Task::perform(request, |reply| Msg::Replied(reply.map_err(Failure::from)))
    }

    /// À esquerda, o que é o Call; à direita, o formulário.
    pub fn view(&self) -> Element<'_, Msg> {
        let muted = theme::c().muted;
        let words = column![
            text("A sala está aberta.").size(44).line_height(1.1).font(theme::TITLE),
            text("Voz, tela e conversa com a sua turma, sem precisar ligar para ninguém.")
                .size(16)
                .line_height(1.5)
                .color(muted),
        ]
        .spacing(16)
        .max_width(400);
        let intro = container(column![
            text("Call").size(28).font(theme::TITLE),
            center(words).align_x(iced::Alignment::Start),
            text!("Versão {}", env!("CARGO_PKG_VERSION")).size(12).color(muted),
        ])
        .padding(48)
        .width(Length::FillPortion(2))
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(theme::c().panel.into()),
            ..container::Style::default()
        });

        let card = match &self.sent {
            Some(sent) => self.code_card(sent),
            None => self.form_card(),
        };
        let mut fields = card.fields;
        if let Some(error) = &self.error {
            let color = theme::c().danger;
            let icon = chat::icon(chat::ALERT, 18.0, color);
            fields = fields.push(row![icon, text(error).color(color)].spacing(8));
        }
        let submit = if self.busy { "Aguarde…" } else { card.submit };
        let body = column![
            text(card.title).size(28).font(theme::TITLE),
            fields,
            button(text(submit).size(15).font(chat::bold()).center().width(Length::Fill))
                .width(Length::Fill)
                .padding([12, 14])
                .on_press_maybe((!self.busy).then_some(Msg::Submit))
                .style(theme::primary_button),
            card.links.width(Length::Fill).align_x(iced::Alignment::Center),
        ]
        .spacing(20)
        .max_width(360);
        // Criando conta numa janela baixa, os campos não cabem: rolam.
        let form = container(chat::scroll(container(body).padding(24).center_x(Length::Fill)))
            .width(Length::FillPortion(3))
            .center_y(Length::Fill);
        row![intro, form].into()
    }

    fn form_card(&self) -> Card<'_> {
        let fields = Column::new().spacing(16);
        match self.step {
            Step::Login => Card {
                title: "Entrar",
                submit: "Entrar",
                fields: fields
                    .push(self.field("Login ou e-mail", Field::Login).id(FIRST_FIELD))
                    .push(self.field("Senha", Field::Password)),
                links: column![
                    self.link("Esqueci a senha", Msg::Go(Step::Forgot)),
                    self.question("Ainda não tem conta?", "Criar conta", Step::Register),
                ],
            },
            Step::Register => Card {
                title: "Criar conta",
                submit: "Criar conta",
                fields: fields
                    .push(self.field("Login", Field::Login).id(FIRST_FIELD))
                    .push(hint("Só você sabe o login. Os outros veem o nome de usuário."))
                    .push(self.field("Nome de usuário (o @ que os outros veem)", Field::Username))
                    .push(self.field("Nome de exibição", Field::DisplayName))
                    .push(self.field("E-mail", Field::Email))
                    .push(hint("Você confirma com um código. Só você o vê."))
                    .push(self.field("Senha", Field::Password)),
                links: column![self.question("Já tem conta?", "Entrar", Step::Login)],
            },
            Step::Forgot => Card {
                title: "Esqueci a senha",
                submit: "Mandar o código",
                fields: fields
                    .push(hint("Mandamos um código para o e-mail da sua conta."))
                    .push(self.field("Login ou e-mail", Field::Login).id(FIRST_FIELD)),
                links: column![self.link("Voltar", Msg::Go(Step::Login))],
            },
            Step::Email => Card {
                title: "Adicione seu e-mail",
                submit: "Mandar o código",
                fields: fields
                    .push(hint(
                        "Ele protege a sua conta: ao entrar, você confirma um código que vai para \
                         ele, e é por ele que se troca uma senha esquecida. Ninguém mais o vê.",
                    ))
                    .push(self.field("E-mail", Field::Email).id(FIRST_FIELD)),
                links: column![self.link("Sair da conta", Msg::SignOut)],
            },
        }
    }

    /// A tela que pede o código de `sent`.
    fn code_card<'a>(&'a self, sent: &'a Sent) -> Card<'a> {
        let len = self.code_len();
        let to = match &sent.code.email_hint {
            Some(email) => format!("Digite o código de {len} números que mandamos para {email}."),
            // Não diz se a conta existe.
            None => format!(
                "Se a conta existir e tiver um e-mail, mandamos um código de {len} números para ele."
            ),
        };
        let mut fields = Column::new()
            .spacing(16)
            .push(hint(to))
            .push(self.field("Código", Field::Code).id(FIRST_FIELD));
        let (title, submit, back) = match self.step {
            Step::Login => ("Digite o código", "Entrar", "Voltar"),
            Step::Register => ("Confirme seu e-mail", "Criar conta", "Corrigir o e-mail"),
            Step::Email => ("Confirme seu e-mail", "Confirmar", "Corrigir o e-mail"),
            Step::Forgot => {
                fields = fields.push(self.field("Senha nova", Field::Password));
                ("Troque a senha", "Trocar a senha e entrar", "Voltar")
            }
        };
        let resend: Element<'_, Msg> = match self.resend_wait() {
            Some(secs) => container(
                text!("Não chegou? Olhe o spam ou peça outro em {secs} s.").color(theme::c().muted),
            )
            .padding([4, 6])
            .into(),
            None => self.link("Mandar outro código", Msg::Resend),
        };
        Card { title, submit, fields, links: column![resend, self.link(back, Msg::Back)] }
    }

    fn field<'a>(&'a self, label: &'a str, field: Field) -> Labeled<'a> {
        let input = text_input("", self.form.get(field))
            .on_input(move |typed| Msg::Edit(field, typed))
            .on_submit(Msg::Submit)
            .secure(field == Field::Password)
            .size(15)
            .padding([12, 14])
            .style(chat::field_style);
        Labeled { label, input }
    }

    fn link<'a>(&self, label: &'a str, msg: Msg) -> Element<'a, Msg> {
        button(text(label).font(chat::bold()).color(theme::c().accent_text))
            .padding([4, 6])
            .on_press_maybe((!self.busy).then_some(msg))
            .style(theme::ghost_button)
            .into()
    }

    fn question<'a>(&self, question: &'a str, link: &'a str, step: Step) -> Element<'a, Msg> {
        row![text(question).color(theme::c().muted), self.link(link, Msg::Go(step))]
            .align_y(iced::Alignment::Center)
            .into()
    }
}

/// O que muda de uma tela para outra.
struct Card<'a> {
    title: &'a str,
    submit: &'a str,
    fields: Column<'a, Msg>,
    links: Column<'a, Msg>,
}

/// Um campo com o nome em cima.
struct Labeled<'a> {
    label: &'a str,
    input: text_input::TextInput<'a, Msg>,
}

impl Labeled<'_> {
    fn id(self, id: &'static str) -> Self {
        Self { input: self.input.id(id), ..self }
    }
}

impl<'a> From<Labeled<'a>> for Element<'a, Msg> {
    fn from(field: Labeled<'a>) -> Self {
        column![text(field.label).font(chat::bold()), field.input].spacing(6).into()
    }
}

fn hint<'a>(words: impl text::IntoFragment<'a>) -> Element<'a, Msg> {
    text(words).line_height(1.4).color(theme::c().muted).into()
}

fn focus() -> Task<Msg> {
    iced::widget::operation::focus(FIRST_FIELD)
}

impl Form {
    fn get(&self, field: Field) -> &str {
        match field {
            Field::Login => &self.login,
            Field::Username => &self.username,
            Field::DisplayName => &self.display_name,
            Field::Email => &self.email,
            Field::Password => &self.password,
            Field::Code => &self.code,
        }
    }

    fn value(&mut self, field: Field) -> &mut String {
        match field {
            Field::Login => &mut self.login,
            Field::Username => &mut self.username,
            Field::DisplayName => &mut self.display_name,
            Field::Email => &mut self.email,
            Field::Password => &mut self.password,
            Field::Code => &mut self.code,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api() -> ApiClient {
        ApiClient::new("http://localhost")
    }

    fn ana() -> User {
        User {
            id: proto::UserId(uuid::Uuid::nil()),
            username: "ana".into(),
            display_name: "Ana".into(),
            avatar: None,
            status: Default::default(),
        }
    }

    fn code(hint: Option<&str>) -> Reply {
        let challenge = uuid::Uuid::nil();
        Reply::Code(CodeSent { challenge, email_hint: hint.map(str::to_owned) })
    }

    fn failure(text: &str) -> Failure {
        Failure { text: text.into(), wrong_code: false, unauthorized: false }
    }

    /// Faz o que a tela faria com `msg`, sem mandar o pedido.
    fn step(entrance: &mut Entrance, msg: Msg) -> Next {
        entrance.update(&api(), msg)
    }

    fn typed(entrance: &mut Entrance, field: Field, value: &str) {
        let _ = step(entrance, Msg::Edit(field, value.to_owned()));
    }

    #[test]
    fn the_last_digit_sends_the_code() {
        let mut e = Entrance::new(None);
        let _ = step(&mut e, Msg::Submit);
        assert!(e.busy);
        let _ = step(&mut e, Msg::Replied(Ok(code(Some("an***@ex***.com")))));
        assert!(!e.busy && e.sent.is_some());

        typed(&mut e, Field::Code, "12345");
        assert!(!e.busy);
        typed(&mut e, Field::Code, "123 456");
        assert!(e.busy);
        assert_eq!(e.form.code, "123456");

        let reply = step(&mut e, Msg::Replied(Ok(Reply::In(ana()))));
        assert!(matches!(reply, Next::Enter(user) if user == ana()));
    }

    #[test]
    fn a_wrong_code_empties_the_field_and_a_network_error_does_not() {
        let mut e = Entrance::new(None);
        let _ = step(&mut e, Msg::Replied(Ok(code(None))));
        typed(&mut e, Field::Code, "123456");
        let _ = step(&mut e, Msg::Replied(Err(failure("sem rede"))));
        assert_eq!((e.form.code.as_str(), e.error.as_deref()), ("123456", Some("sem rede")));
        // Mexer no que já estava completo não manda de novo sozinho.
        typed(&mut e, Field::Code, "1234567");
        assert!(!e.busy);

        let _ = step(&mut e, Msg::Submit);
        assert!(e.busy && e.error.is_none());
        let wrong = Failure { wrong_code: true, ..failure("código errado") };
        let _ = step(&mut e, Msg::Replied(Err(wrong)));
        assert_eq!((e.form.code.as_str(), e.error.as_deref()), ("", Some("código errado")));
    }

    #[test]
    fn a_new_password_waits_for_the_button() {
        let mut e = Entrance::new(None);
        typed(&mut e, Field::Password, "a esquecida");
        let _ = step(&mut e, Msg::Go(Step::Forgot));
        let _ = step(&mut e, Msg::Replied(Ok(code(None))));
        assert_eq!(e.form.password, "", "a senha nova começa em branco");
        typed(&mut e, Field::Code, "12345678");
        assert!(!e.busy);
        let _ = step(&mut e, Msg::Submit);
        assert!(e.busy);
    }

    #[test]
    fn going_back_keeps_the_form_and_waits_for_the_answer() {
        let mut e = Entrance::new(None);
        let _ = step(&mut e, Msg::Go(Step::Register));
        typed(&mut e, Field::Email, "ana@exemplo.com");
        typed(&mut e, Field::Password, "senha-forte-1");
        let _ = step(&mut e, Msg::Submit);
        let _ = step(&mut e, Msg::Go(Step::Login));
        assert_eq!(e.step, Step::Register, "com um pedido no ar, a tela não muda");
        let _ = step(&mut e, Msg::Replied(Ok(code(Some("an***@ex***.com")))));

        let _ = step(&mut e, Msg::Back);
        assert!(e.sent.is_none());
        assert_eq!(e.form.email, "ana@exemplo.com");
        assert_eq!(e.form.password, "senha-forte-1");
    }

    #[test]
    fn another_code_only_after_the_countdown() {
        let mut e = Entrance::new(None);
        assert!(!e.is_counting());
        let _ = step(&mut e, Msg::Replied(Ok(code(None))));
        assert!(e.is_counting());
        let _ = step(&mut e, Msg::Resend);
        assert!(!e.busy);

        let past = Instant::now().checked_sub(std::time::Duration::from_secs(61));
        // Logo depois de ligar a máquina, o relógio não tem 61 s para trás.
        let Some(past) = past else { return };
        e.sent.as_mut().unwrap().at = past;
        assert!(!e.is_counting());
        let _ = step(&mut e, Msg::Resend);
        assert!(e.busy);
        let _ = step(&mut e, Msg::Replied(Ok(Reply::Resent)));
        assert!(e.is_counting());
    }

    #[test]
    fn an_account_without_email_enters_after_confirming_one() {
        let mut e = Entrance::email(ana());
        typed(&mut e, Field::Email, "ana@exemplo.com");
        let _ = step(&mut e, Msg::Submit);
        let _ = step(&mut e, Msg::Replied(Ok(code(Some("an***@ex***.com")))));
        typed(&mut e, Field::Code, "123456");
        let reply = step(&mut e, Msg::Replied(Ok(Reply::EmailSet)));
        assert!(matches!(reply, Next::Enter(user) if user == ana()));
    }

    #[test]
    fn a_session_that_ended_goes_back_to_the_login() {
        let ended = || Failure { unauthorized: true, ..failure("sessão inválida") };
        let mut e = Entrance::email(ana());
        let _ = step(&mut e, Msg::Replied(Err(ended())));
        assert_eq!(e.step, Step::Login);
        assert!(e.error.as_deref().unwrap().contains("Entre de novo"));

        // Ao entrar, o 401 é a senha errada, e o texto do servidor é o que vale.
        let _ = step(&mut e, Msg::Replied(Err(failure("login ou senha inválidos"))));
        assert_eq!(e.error.as_deref(), Some("login ou senha inválidos"));
    }

    #[test]
    fn only_the_right_error_is_a_wrong_code() {
        let api = |status, code| ApiError::Api {
            status,
            body: proto::ErrorResponse { code, message: "x".into() },
        };
        assert!(Failure::from(api(422, ErrorCode::InvalidCode)).wrong_code);
        let other = Failure::from(api(401, ErrorCode::Unauthorized));
        assert!(!other.wrong_code && other.unauthorized);
        assert!(!Failure::from(ApiError::Status(500)).wrong_code);
    }

    #[test]
    fn every_screen_draws() {
        for step in [Step::Login, Step::Register, Step::Forgot, Step::Email] {
            let mut e = Entrance { step, ..Entrance::new(Some("erro".into())) };
            drop(e.view());
            let _ = e.update(&api(), Msg::Replied(Ok(code(None))));
            drop(e.view());
        }
    }
}
