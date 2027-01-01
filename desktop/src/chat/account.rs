//! A aba Conta das Configurações: os nomes, o e-mail, a senha e os aparelhos com a conta aberta.

use call_core::ui::{clean_code, last_used_label, resend_wait};
use chrono::Utc;
use iced::widget::column;
use proto::{
    Account, ChangeDisplayNameRequest, ChangeEmailRequest, ChangeLoginRequest,
    ChangePasswordRequest, ChangeUsernameRequest, CodeSent, ResendCodeRequest, Session,
    VerifyCodeRequest,
    auth::{CODE_LEN, USERNAME_EVERY_DAYS, mask_email, mask_login},
};
use uuid::Uuid;

use super::*;

/// O primeiro campo de cada formulário: só existe um por vez.
const FIRST_FIELD: &str = "primeiro-campo-da-conta";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name {
    Display,
    /// O `@`.
    Username,
    Login,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    /// A senha atual.
    Password,
    NewPassword,
    Email,
    Code,
}

#[derive(Debug, Clone)]
pub enum AccountMsg {
    Load,
    Loaded(Res<(Account, Vec<Session>)>),
    ChangeName(Name),
    ChangePassword,
    ChangeEmail,
    Cancel,
    Typed(Field, String),
    Submit,
    /// O nome exibido ou o `@`.
    Renamed(Res<User>),
    LoginChanged(Res<Account>),
    PasswordChanged(Res<()>),
    CodeSent(Res<CodeSent>),
    EmailChanged(Res<Account>),
    Resend,
    Resent(Res<()>),
    End(Uuid),
    EndOthers,
    Ended(Res<()>),
}

/// O que está sendo trocado: uma coisa por vez.
enum Edit {
    Name(Name),
    Password,
    Email,
    /// O código foi para o e-mail novo, e quando foi o último envio.
    Code(CodeSent, Instant),
}

#[derive(Default)]
struct Form {
    name: String,
    password: String,
    new_password: String,
    email: String,
    code: String,
}

#[derive(Default)]
pub(super) struct AccountPage {
    /// `None`: ainda não chegou.
    loaded: Option<Result<(Account, Vec<Session>), String>>,
    edit: Option<Edit>,
    form: Form,
    busy: bool,
    /// O que deu certo ou não na última ação.
    said: Option<Result<&'static str, String>>,
}

impl AccountPage {
    /// As Configurações abriram, fecharam ou mudaram de aba: nada digitado fica para trás.
    pub(super) fn close_edit(&mut self) {
        self.edit = None;
        self.form = Form::default();
        self.said = None;
    }

    /// A conta mudou, e o formulário acabou.
    fn changed(&mut self, account: Account, said: &'static str) {
        self.close_edit();
        self.said = Some(Ok(said));
        if let Some(Ok((current, _))) = &mut self.loaded {
            *current = account;
        }
    }

    fn open(&mut self, edit: Edit) -> Task<Msg> {
        self.close_edit();
        self.edit = Some(edit);
        iced::widget::operation::focus(FIRST_FIELD)
    }
}

impl Chat {
    /// Um formulário da aba Conta está aberto.
    pub fn editing_account(&self) -> bool {
        self.account.edit.is_some()
    }

    pub(super) fn on_account(&mut self, msg: AccountMsg) -> Task<Msg> {
        let page = &mut self.account;
        match msg {
            AccountMsg::Load => {
                return self.call(
                    |api| async move { Ok((api.account().await?, api.sessions().await?)) },
                    |res| Msg::Account(AccountMsg::Loaded(res)),
                );
            }
            AccountMsg::Loaded(res) => {
                self.expired |= res.as_ref().is_err_and(|err| err.is_unauthorized());
                page.loaded = Some(res.map_err(|err| err.to_string()));
            }
            AccountMsg::ChangeName(name) => {
                let task = page.open(Edit::Name(name));
                if name == Name::Display {
                    page.form.name.clone_from(&self.me.display_name);
                }
                return task;
            }
            AccountMsg::ChangePassword => return page.open(Edit::Password),
            AccountMsg::ChangeEmail => return page.open(Edit::Email),
            AccountMsg::Cancel => page.close_edit(),
            AccountMsg::Typed(Field::Code, typed) => {
                let code = clean_code(&typed, CODE_LEN);
                let complete = code.len() == CODE_LEN && code != page.form.code;
                page.form.code = code;
                if complete {
                    return self.submit_account();
                }
            }
            AccountMsg::Typed(field, typed) => match field {
                Field::Name => page.form.name = typed,
                Field::Password => page.form.password = typed,
                Field::NewPassword => page.form.new_password = typed,
                Field::Email | Field::Code => page.form.email = typed,
            },
            AccountMsg::Submit => return self.submit_account(),
            AccountMsg::Renamed(res) => {
                if let Some(me) = self.account_answer(res) {
                    self.update_user(&me);
                    self.account.close_edit();
                    self.account.said = Some(Ok("Nome trocado. Os outros já veem o novo."));
                }
            }
            AccountMsg::LoginChanged(res) => {
                if let Some(account) = self.account_answer(res) {
                    self.account.changed(account, "Login trocado. Use o novo para entrar.");
                }
            }
            AccountMsg::PasswordChanged(res) => {
                if self.account_answer(res).is_some() {
                    self.account.close_edit();
                    self.account.said =
                        Some(Ok("Senha trocada. Os outros aparelhos saíram da conta."));
                    return self.on_account(AccountMsg::Load);
                }
            }
            AccountMsg::CodeSent(res) => {
                if let Some(sent) = self.account_answer(res) {
                    return self.account.open(Edit::Code(sent, Instant::now()));
                }
            }
            AccountMsg::EmailChanged(res) => {
                if let Some(account) = self.account_answer(res) {
                    self.account.changed(account, "E-mail trocado.");
                }
            }
            AccountMsg::Resend => {
                if let Some(Edit::Code(sent, _)) = &page.edit {
                    let req = ResendCodeRequest { challenge: sent.challenge };
                    page.busy = true;
                    return self.call(
                        |api| async move { api.resend_code(&req).await },
                        |res| Msg::Account(AccountMsg::Resent(res)),
                    );
                }
            }
            AccountMsg::Resent(res) => {
                if self.account_answer(res).is_some()
                    && let Some(Edit::Code(_, at)) = &mut self.account.edit
                {
                    *at = Instant::now();
                    self.account.form.code.clear();
                }
            }
            AccountMsg::End(session) => {
                page.busy = true;
                return self.call(
                    move |api| async move { api.end_session(session).await },
                    |res| Msg::Account(AccountMsg::Ended(res)),
                );
            }
            AccountMsg::EndOthers => {
                page.busy = true;
                return self.call(
                    |api| async move { api.end_other_sessions().await },
                    |res| Msg::Account(AccountMsg::Ended(res)),
                );
            }
            AccountMsg::Ended(res) => {
                // Também no erro: a sessão pode ter acabado por outro caminho.
                let _ = self.account_answer(res);
                return self.on_account(AccountMsg::Load);
            }
        }
        Task::none()
    }

    /// A resposta de uma ação; o erro vai para a tela.
    fn account_answer<T>(&mut self, res: Res<T>) -> Option<T> {
        let page = &mut self.account;
        page.busy = false;
        match res {
            Ok(value) => {
                page.said = None;
                Some(value)
            }
            Err(err) => {
                self.expired |= err.is_unauthorized();
                if matches!(&*err, ApiError::Api { body, .. } if body.code == ErrorCode::InvalidCode)
                {
                    page.form.code.clear();
                }
                page.said = Some(Err(err.to_string()));
                None
            }
        }
    }

    fn submit_account(&mut self) -> Task<Msg> {
        let page = &mut self.account;
        let Some(edit) = page.edit.as_ref().filter(|_| !page.busy) else { return Task::none() };
        let form = &page.form;
        let password = form.password.clone();
        let name = form.name.clone();
        let task = match edit {
            Edit::Name(Name::Display) => {
                let req = ChangeDisplayNameRequest { display_name: name };
                self.call(
                    |api| async move { api.change_display_name(&req).await },
                    |res| Msg::Account(AccountMsg::Renamed(res)),
                )
            }
            Edit::Name(Name::Username) => {
                let req = ChangeUsernameRequest { username: name, password };
                self.call(
                    |api| async move { api.change_username(&req).await },
                    |res| Msg::Account(AccountMsg::Renamed(res)),
                )
            }
            Edit::Name(Name::Login) => {
                let req = ChangeLoginRequest { login: name, password };
                self.call(
                    |api| async move { api.change_login(&req).await },
                    |res| Msg::Account(AccountMsg::LoginChanged(res)),
                )
            }
            Edit::Password => {
                let req =
                    ChangePasswordRequest { password, new_password: form.new_password.clone() };
                self.call(
                    |api| async move { api.change_password(&req).await },
                    |res| Msg::Account(AccountMsg::PasswordChanged(res)),
                )
            }
            Edit::Email => {
                let req = ChangeEmailRequest { email: form.email.trim().to_owned(), password };
                self.call(
                    |api| async move { api.change_email(&req).await },
                    |res| Msg::Account(AccountMsg::CodeSent(res)),
                )
            }
            Edit::Code(sent, _) => {
                let req = VerifyCodeRequest { challenge: sent.challenge, code: form.code.clone() };
                self.call(
                    |api| async move { api.verify_email(&req).await },
                    |res| Msg::Account(AccountMsg::EmailChanged(res)),
                )
            }
        };
        self.account.busy = true;
        self.account.said = None;
        task
    }

    pub(super) fn account_settings(&self) -> Element<'_, Msg> {
        let muted = theme::c().muted;
        let name = self.me.display_name.as_str();
        let me = row![
            avatar(self.me.id, name, 56.0, false),
            column![
                text(name).size(18).font(bold()),
                text!("@{}", self.me.username).size(13).color(muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            action(DOOR, "Sair da conta", Some(Msg::Logout), Tone::Danger),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center);

        let page = &self.account;
        let mut body = column![].spacing(4);
        match &page.loaded {
            None => body = body.push(text("Carregando…").color(muted)),
            Some(Err(why)) => {
                let again = small_button("Tentar de novo", Some(Msg::Account(AccountMsg::Load)));
                body = body.push(setting("Não consegui carregar a conta", why.clone(), again));
            }
            Some(Ok((account, sessions))) => {
                if page.edit.is_none() {
                    body = body.push(said(page.said.as_ref()));
                }
                let names = [
                    (Name::Display, "Nome exibido", self.me.display_name.clone()),
                    (Name::Username, "Nome de usuário", format!("@{}", self.me.username)),
                    (Name::Login, "Login", format!("{}, só você vê", mask_login(&account.login))),
                ];
                for (name, label, now) in names {
                    let change =
                        small_button("Trocar", Some(Msg::Account(AccountMsg::ChangeName(name))));
                    body = body.push(setting(label, now, change));
                    if matches!(page.edit, Some(Edit::Name(editing)) if editing == name) {
                        body = body.push(page.edit_form());
                    }
                }
                // Sem e-mail e com a conta aberta, o servidor é que não manda e-mails.
                if let Some(email) = &account.email {
                    let change =
                        small_button("Trocar", Some(Msg::Account(AccountMsg::ChangeEmail)));
                    body = body.push(setting("E-mail", mask_email(email), change));
                }
                if matches!(page.edit, Some(Edit::Email | Edit::Code(..))) {
                    body = body.push(page.edit_form());
                }
                let change = small_button("Trocar", Some(Msg::Account(AccountMsg::ChangePassword)));
                body = body.push(setting("Senha", "••••••••".to_owned(), change));
                if matches!(page.edit, Some(Edit::Password)) {
                    body = body.push(page.edit_form());
                }
                body = body.push(page.sessions_list(sessions));
            }
        }
        column![container(me).padding([12, 0]), scroll(body).spacing(8).height(Length::Fill)]
            .spacing(4)
            .into()
    }
}

impl AccountPage {
    fn sessions_list<'a>(&'a self, sessions: &'a [Session]) -> Element<'a, Msg> {
        let now = Utc::now();
        let press = |msg| (!self.busy).then_some(Msg::Account(msg));
        let mut list = column![settings_title("Aparelhos com a conta aberta")].spacing(4);
        for session in sessions {
            let device = session.device.as_deref().unwrap_or("Aparelho sem nome");
            let row = if session.current {
                setting(device, "Este aparelho".to_owned(), space())
            } else {
                let end = small_button("Encerrar", press(AccountMsg::End(session.id)));
                setting(device, last_used_label(session.last_used_at, now), end)
            };
            list = list.push(row);
        }
        if sessions.iter().filter(|session| !session.current).count() > 1 {
            let all = small_button("Encerrar todos os outros", press(AccountMsg::EndOthers));
            list = list.push(container(all).padding([6, 0]));
        }
        list.into()
    }

    /// O formulário do que está sendo trocado, embaixo da linha dele.
    fn edit_form(&self) -> Element<'_, Msg> {
        let Some(edit) = &self.edit else { return space().into() };
        let form = &self.form;
        let hint = |words: String| text(words).size(13).color(theme::c().muted);
        let fields = column![].spacing(12);
        let (fields, submit) = match edit {
            Edit::Name(name) => {
                let password = || field("Senha atual", &form.password, Field::Password, false);
                let typed = |label| field(label, &form.name, Field::Name, true);
                let fields = match name {
                    Name::Display => fields
                        .push(typed("Nome exibido"))
                        .push(hint("É o que aparece nas conversas e nas salas.".to_owned())),
                    Name::Username => fields
                        .push(typed("Nome de usuário novo"))
                        .push(password())
                        .push(hint(format!(
                            "Letras minúsculas, números, _ e ponto. Dá para trocar uma vez a cada \
                             {USERNAME_EVERY_DAYS} dias, e o antigo fica guardado por esse tempo."
                        ))),
                    Name::Login => fields
                        .push(typed("Login novo"))
                        .push(password())
                        .push(hint("É com ele que você entra. Ninguém mais o vê.".to_owned())),
                };
                (fields, "Salvar")
            }
            Edit::Password => (
                fields
                    .push(field("Senha atual", &form.password, Field::Password, true))
                    .push(field("Senha nova", &form.new_password, Field::NewPassword, false))
                    .push(hint("Os outros aparelhos saem da conta.".to_owned())),
                "Trocar a senha",
            ),
            Edit::Email => (
                fields.push(field("E-mail novo", &form.email, Field::Email, true)).push(field(
                    "Senha atual",
                    &form.password,
                    Field::Password,
                    false,
                )),
                "Mandar o código",
            ),
            Edit::Code(sent, at) => {
                let to = sent.email_hint.as_deref().unwrap_or("o e-mail novo");
                let resend: Element<'_, Msg> = match resend_wait(at.elapsed().as_secs()) {
                    Some(secs) => {
                        hint(format!("Não chegou? Olhe o spam ou peça outro em {secs} s.")).into()
                    }
                    None => small_button(
                        "Mandar outro código",
                        (!self.busy).then_some(Msg::Account(AccountMsg::Resend)),
                    ),
                };
                (
                    fields
                        .push(hint(format!(
                            "Digite o código de {CODE_LEN} números que mandamos para {to}."
                        )))
                        .push(field("Código", &form.code, Field::Code, true))
                        .push(resend),
                    "Confirmar",
                )
            }
        };
        let submit = if self.busy { "Aguarde…" } else { submit };
        let buttons = row![
            button(text(submit).font(bold()))
                .padding([8, 14])
                .on_press_maybe((!self.busy).then_some(Msg::Account(AccountMsg::Submit)))
                .style(theme::primary_button),
            button("Cancelar")
                .padding([8, 14])
                .on_press_maybe((!self.busy).then_some(Msg::Account(AccountMsg::Cancel)))
                .style(theme::ghost_button),
        ]
        .spacing(8);
        container(fields.push(said(self.said.as_ref())).push(buttons).max_width(360))
            .padding(16)
            .width(Length::Fill)
            .style(|_| section_style())
            .into()
    }
}

fn field<'a>(label: &'a str, value: &'a str, field: Field, first: bool) -> Element<'a, Msg> {
    let mut input = text_input("", value)
        .on_input(move |typed| Msg::Account(AccountMsg::Typed(field, typed)))
        .on_submit(Msg::Account(AccountMsg::Submit))
        .secure(matches!(field, Field::Password | Field::NewPassword))
        .padding([8, 12])
        .style(field_style);
    if first {
        input = input.id(FIRST_FIELD);
    }
    column![text(label).size(13).font(bold()), input].spacing(4).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: Uuid = Uuid::from_u128(2);

    fn session(id: u128, current: bool) -> Session {
        Session {
            id: Uuid::from_u128(id),
            device: (id != 3).then(|| "PC".to_owned()),
            last_used_at: Utc::now(),
            current,
        }
    }

    fn api_error(code: ErrorCode, status: u16) -> Arc<ApiError> {
        let message = "não deu".to_owned();
        Arc::new(ApiError::Api { status, body: proto::ErrorResponse { code, message } })
    }

    /// Com a conta já carregada. As tarefas não rodam: só o estado muda.
    fn chat() -> Chat {
        let me = User {
            id: UserId(Uuid::from_u128(9)),
            username: "ana".into(),
            display_name: "Ana".into(),
            avatar: None,
            status: Default::default(),
        };
        let mut chat = Chat::new(ApiClient::new("http://localhost"), me).0;
        chat.section = Section::Account;
        let account = Account { login: "entra".into(), email: Some("ana@exemplo.com".into()) };
        let sessions = vec![session(1, true), session(2, false), session(3, false)];
        let _ = chat.on_account(AccountMsg::Loaded(Ok((account, sessions))));
        chat
    }

    fn typed(chat: &mut Chat, field: Field, value: &str) {
        let _ = chat.on_account(AccountMsg::Typed(field, value.into()));
    }

    fn sent() -> CodeSent {
        CodeSent { challenge: Uuid::nil(), email_hint: Some("no***@ex***.com".into()) }
    }

    #[test]
    fn a_new_password_clears_what_was_typed() {
        let mut chat = chat();
        let _ = chat.on_account(AccountMsg::ChangePassword);
        typed(&mut chat, Field::Password, "senha-forte-1");
        typed(&mut chat, Field::NewPassword, "senha-forte-2");
        let _ = chat.on_account(AccountMsg::Submit);
        assert!(chat.account.busy);
        drop(chat.account_settings());

        let wrong = api_error(ErrorCode::Validation, 422);
        let _ = chat.on_account(AccountMsg::PasswordChanged(Err(wrong)));
        assert!(!chat.account.busy && !chat.expired);
        assert_eq!(chat.account.form.new_password, "senha-forte-2", "dá para corrigir");
        assert!(matches!(&chat.account.said, Some(Err(why)) if why == "não deu"));

        let _ = chat.on_account(AccountMsg::PasswordChanged(Ok(())));
        assert!(chat.account.edit.is_none());
        assert_eq!(chat.account.form.password, "");
        assert!(matches!(chat.account.said, Some(Ok(_))));
        drop(chat.account_settings());
    }

    #[test]
    fn the_new_names_show_when_the_server_accepts() {
        let mut chat = chat();
        let _ = chat.on_account(AccountMsg::ChangeName(Name::Display));
        assert_eq!(chat.account.form.name, "Ana", "parte do nome de agora");
        typed(&mut chat, Field::Name, "Ana Maria");
        let _ = chat.on_account(AccountMsg::Submit);
        assert!(chat.account.busy);
        assert_eq!(chat.me.display_name, "Ana");
        let me = User { display_name: "Ana Maria".into(), ..chat.me.clone() };
        let _ = chat.on_account(AccountMsg::Renamed(Ok(me)));
        assert_eq!(chat.me.display_name, "Ana Maria");
        assert!(chat.account.edit.is_none() && matches!(chat.account.said, Some(Ok(_))));

        for name in [Name::Username, Name::Login] {
            let _ = chat.on_account(AccountMsg::ChangeName(name));
            assert_eq!(chat.account.form.name, "");
            typed(&mut chat, Field::Name, "nova");
            typed(&mut chat, Field::Password, "senha-forte-1");
            drop(chat.account_settings());
            let _ = chat.on_account(AccountMsg::Submit);
            let taken = api_error(ErrorCode::Conflict, 409);
            let _ = chat.on_account(AccountMsg::LoginChanged(Err(taken)));
            assert_eq!(chat.account.form.name, "nova", "dá para corrigir");
        }
        let account = Account { login: "nova".into(), email: None };
        let _ = chat.on_account(AccountMsg::LoginChanged(Ok(account.clone())));
        assert!(chat.account.edit.is_none());
        assert!(matches!(&chat.account.loaded, Some(Ok((now, _))) if *now == account));
    }

    #[test]
    fn the_new_email_shows_after_the_code() {
        let mut chat = chat();
        let _ = chat.on_account(AccountMsg::ChangeEmail);
        typed(&mut chat, Field::Email, "nova@exemplo.com");
        let _ = chat.on_account(AccountMsg::Submit);
        let _ = chat.on_account(AccountMsg::CodeSent(Ok(sent())));
        drop(chat.account_settings());

        typed(&mut chat, Field::Code, "12345");
        assert!(!chat.account.busy);
        typed(&mut chat, Field::Code, "123456");
        assert!(chat.account.busy, "o último algarismo manda");
        let wrong = api_error(ErrorCode::InvalidCode, 422);
        let _ = chat.on_account(AccountMsg::EmailChanged(Err(wrong)));
        assert_eq!(chat.account.form.code, "");

        let account = Account { login: "entra".into(), email: Some("nova@exemplo.com".into()) };
        let _ = chat.on_account(AccountMsg::EmailChanged(Ok(account.clone())));
        assert!(chat.account.edit.is_none());
        assert!(matches!(&chat.account.loaded, Some(Ok((now, _))) if *now == account));
    }

    #[test]
    fn leaving_the_tab_forgets_the_password() {
        let mut chat = chat();
        let _ = chat.on_account(AccountMsg::ChangePassword);
        typed(&mut chat, Field::Password, "senha-forte-1");
        let _ = chat.update(Msg::Settings(None));
        assert_eq!(chat.account.form.password, "");
        assert!(chat.account.edit.is_none());
    }

    #[test]
    fn one_action_at_a_time_and_a_dead_session_signs_out() {
        let mut chat = chat();
        let _ = chat.on_account(AccountMsg::End(PHONE));
        assert!(chat.account.busy);
        let _ = chat.on_account(AccountMsg::Ended(Err(api_error(ErrorCode::NotFound, 404))));
        assert!(!chat.account.busy && !chat.expired);
        let _ = chat.on_account(AccountMsg::Ended(Err(api_error(ErrorCode::Unauthorized, 401))));
        assert!(chat.expired);
    }
}
