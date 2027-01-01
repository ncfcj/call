//! Entrar, criar a conta e cuidar dela: os nomes, o e-mail, a senha e os aparelhos com a conta
//! aberta.

use api_client::Entry;
use chrono::Utc;
use proto::{
    ChangeDisplayNameRequest, ChangeEmailRequest, ChangeLoginRequest, ChangePasswordRequest,
    ChangeUsernameRequest, CodeSent, ForgotPasswordRequest, LoginRequest, RegisterRequest,
    ResendCodeRequest, ResetPasswordRequest, VerifyCodeRequest,
    auth::{CODE_LEN, CODE_RESEND_SECS, RESET_CODE_LEN, mask_email, mask_login},
};
use uuid::Uuid;

use crate::{
    app::{AppResult, CallApp, known},
    view::{AccountPage, CodeRequest, OpenSession},
};

fn code_request(sent: CodeSent, digits: usize) -> CodeRequest {
    CodeRequest {
        challenge: sent.challenge.to_string(),
        email: sent.email_hint,
        digits: u32::try_from(digits).unwrap_or(u32::MAX),
        resend_secs: u32::try_from(CODE_RESEND_SECS).unwrap_or(u32::MAX),
    }
}

#[uniffi::export]
impl CallApp {
    /// Pede o código que foi para o e-mail; `None` se a conta já abriu.
    pub async fn login(&self, login: String, password: String) -> AppResult<Option<CodeRequest>> {
        let form = LoginRequest { login, password, two_factor: true };
        let sent = self.enter(|api| async move { api.login(&form).await }).await?;
        Ok(sent.map(|sent| code_request(sent, CODE_LEN)))
    }

    /// Como o [`Self::login`]. A conta só nasce com o código.
    pub async fn register(
        &self,
        login: String,
        username: String,
        email: String,
        password: String,
    ) -> AppResult<Option<CodeRequest>> {
        // O nome exibido nasce igual ao `username`.
        let display_name = String::new();
        let form = RegisterRequest { login, username, display_name, password, email };
        let sent = self.enter(|api| async move { api.register(&form).await }).await?;
        Ok(sent.map(|sent| code_request(sent, CODE_LEN)))
    }

    /// Abre a conta com o código do [`Self::login`] ou do [`Self::register`].
    pub async fn verify(&self, challenge: String, code: String) -> AppResult<()> {
        let req = VerifyCodeRequest { challenge: known(&challenge)?, code };
        self.enter(|api| async move { api.verify(&req).await.map(Entry::Open) }).await.map(drop)
    }

    pub async fn resend_code(&self, challenge: String) -> AppResult<()> {
        let req = ResendCodeRequest { challenge: known(&challenge)? };
        self.outside(|api| async move { api.resend_code(&req).await }).await
    }

    /// `login` também pode ser o e-mail. Não diz se a conta existe.
    pub async fn forgot_password(&self, login: String) -> AppResult<CodeRequest> {
        let req = ForgotPasswordRequest { login };
        let sent = self.outside(|api| async move { api.forgot_password(&req).await }).await?;
        Ok(code_request(sent, RESET_CODE_LEN))
    }

    /// Troca a senha esquecida e abre a conta.
    pub async fn reset_password(
        &self,
        challenge: String,
        code: String,
        password: String,
    ) -> AppResult<()> {
        let req = ResetPasswordRequest { challenge: known(&challenge)?, code, password };
        self.enter(|api| async move { api.reset_password(&req).await.map(Entry::Open) })
            .await
            .map(drop)
    }

    // --- Com a conta aberta -----------------------------------------------------------------

    pub async fn account(&self) -> AppResult<AccountPage> {
        self.act(|_, session| async move {
            let account = session.api.account().await?;
            let now = Utc::now();
            let open = |session: proto::Session| OpenSession {
                id: session.id.to_string(),
                device: session.device.unwrap_or_else(|| "Aparelho sem nome".to_owned()),
                used: call_core::ui::last_used_label(session.last_used_at, now),
                current: session.current,
            };
            Ok(AccountPage {
                login: mask_login(&account.login),
                email: account.email.as_deref().map(mask_email),
                sessions: session.api.sessions().await?.into_iter().map(open).collect(),
            })
        })
        .await
    }

    pub async fn change_display_name(&self, name: String) -> AppResult<()> {
        let req = ChangeDisplayNameRequest { display_name: name };
        self.act(|core, session| async move {
            let me = session.api.change_display_name(&req).await?;
            core.know(&session, &me);
            Ok(())
        })
        .await
    }

    /// O `@`, que os outros veem.
    pub async fn change_username(&self, username: String, password: String) -> AppResult<()> {
        let req = ChangeUsernameRequest { username, password };
        self.act(|core, session| async move {
            let me = session.api.change_username(&req).await?;
            core.know(&session, &me);
            Ok(())
        })
        .await
    }

    pub async fn change_login(&self, login: String, password: String) -> AppResult<()> {
        let req = ChangeLoginRequest { login, password };
        self.act(|_, session| async move { session.api.change_login(&req).await.map(drop) }).await
    }

    /// Manda o código para o endereço novo. A conta que ainda não tem e-mail não precisa da senha.
    pub async fn change_email(&self, email: String, password: String) -> AppResult<CodeRequest> {
        let req = ChangeEmailRequest { email, password };
        let sent =
            self.act(|_, session| async move { session.api.change_email(&req).await }).await?;
        Ok(code_request(sent, CODE_LEN))
    }

    /// O e-mail do [`Self::change_email`] passa a valer.
    pub async fn verify_email(&self, challenge: String, code: String) -> AppResult<()> {
        let req = VerifyCodeRequest { challenge: known(&challenge)?, code };
        self.act(|core, session| async move {
            session.api.verify_email(&req).await?;
            // Pode ser o que faltava para o app abrir.
            core.changed();
            Ok(())
        })
        .await
    }

    /// Os outros aparelhos saem da conta.
    pub async fn change_password(&self, password: String, new: String) -> AppResult<()> {
        let req = ChangePasswordRequest { password, new_password: new };
        self.act(|_, session| async move { session.api.change_password(&req).await }).await
    }

    pub async fn end_session(&self, session: String) -> AppResult<()> {
        let id: Uuid = known(&session)?;
        self.act(move |_, session| async move { session.api.end_session(id).await }).await
    }

    /// Encerra todos os aparelhos, menos este.
    pub async fn end_other_sessions(&self) -> AppResult<()> {
        self.act(|_, session| async move { session.api.end_other_sessions().await }).await
    }
}
