//! Autenticação: corpos de REST e regras de validação.
//!
//! As regras ficam aqui para o client validar o formulário com as mesmas regras do servidor.
//! O servidor sempre valida de novo.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{AvatarId, Status, UserId};

/// Usuário como os outros o veem. Nunca inclui o hash da senha nem o login: o `username` é o
/// nome público (`@nome`), e o login é só da pessoa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: UserId,
    pub username: String,
    pub display_name: String,
    /// A foto (`GET /avatars/{id}`); `None` mostra as iniciais. O id muda a cada troca.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<AvatarId>,
    /// O que a pessoa escolheu mostrar; só vale com ela online. Nunca chega `invisible` a outra
    /// pessoa: ela aparece offline. Ausente num servidor antigo, e no autor de uma mensagem.
    #[serde(default, skip_serializing_if = "Status::is_default")]
    pub status: Status,
}

/// `POST /auth/register`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRequest {
    /// O nome de login, privado. Precisa ser diferente do `username`.
    #[serde(default)]
    pub login: String,
    /// O nome público (`@nome`).
    pub username: String,
    /// Só os apps de antes da 0.37.0 o pedem; vazio, a conta nasce com ele igual ao `username`.
    #[serde(default)]
    pub display_name: String,
    pub password: String,
    /// Ausente nos apps de antes do e-mail na conta.
    #[serde(default)]
    pub email: String,
}

/// `POST /auth/login`. A resposta é a sessão (200) ou, com um código a digitar, um [`CodeSent`]
/// (202).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    /// O nome de login. Os apps antigos mandam `username`, e o servidor aceita os dois: nas
    /// contas de antes do login separado, o nome público antigo virou o login.
    /// Também serve o e-mail da conta: é ele quando tem `@`, que o login não aceita.
    #[serde(alias = "username")]
    pub login: String,
    pub password: String,
    /// O app sabe pedir o código do e-mail. Ausente nos apps antigos, que precisam atualizar.
    #[serde(default)]
    pub two_factor: bool,
}

/// Um código foi (ou teria sido) para o e-mail: o app o pede e o devolve com este `challenge`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeSent {
    pub challenge: Uuid,
    /// O e-mail mascarado (`ni***@ou***.com`). Ausente quando dizê-lo revelaria se a conta existe.
    #[serde(default)]
    pub email_hint: Option<String>,
}

/// `POST /auth/verify` (termina o cadastro ou a entrada) e `POST /users/@me/email/verify`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifyCodeRequest {
    pub challenge: Uuid,
    pub code: String,
}

/// `POST /auth/resend`: manda outro código para o mesmo desafio.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResendCodeRequest {
    pub challenge: Uuid,
}

/// `POST /auth/password/forgot`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgotPasswordRequest {
    /// O login ou o e-mail.
    pub login: String,
}

/// `POST /auth/password/reset`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResetPasswordRequest {
    pub challenge: Uuid,
    pub code: String,
    pub password: String,
}

/// `PUT /users/@me/password`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangePasswordRequest {
    pub password: String,
    pub new_password: String,
}

/// `PUT /users/@me/display-name`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeDisplayNameRequest {
    pub display_name: String,
}

/// `PUT /users/@me/username`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeUsernameRequest {
    pub username: String,
    /// A senha atual.
    pub password: String,
}

/// `PUT /users/@me/login`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeLoginRequest {
    pub login: String,
    /// A senha atual.
    pub password: String,
}

/// `PUT /users/@me/email`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangeEmailRequest {
    pub email: String,
    /// A senha atual. Só a conta que ainda não tem e-mail pode deixá-la vazia.
    #[serde(default)]
    pub password: String,
}

/// `GET /users/@me/account`: o que só a própria pessoa vê da conta dela.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Ausente num servidor de antes da 0.37.0.
    #[serde(default)]
    pub login: String,
    pub email: Option<String>,
}

/// Uma sessão aberta da conta, em `GET /users/@me/sessions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub id: Uuid,
    /// O nome que o aparelho mandou em [`DEVICE_HEADER`].
    pub device: Option<String>,
    pub last_used_at: DateTime<Utc>,
    /// É a sessão de quem perguntou.
    pub current: bool,
}

/// O cabeçalho em que o app diz o nome do aparelho ao abrir ou renovar a sessão, em UTF-8.
pub const DEVICE_HEADER: &str = "x-call-device";

/// Resposta de register, login e refresh. O refresh token vai num cookie `HttpOnly`, nunca no corpo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthResponse {
    pub access_token: String,
    /// Segundos até o `access_token` expirar.
    pub expires_in: u64,
    pub user: User,
    /// A conta não tem e-mail, e o servidor pede um: o app só segue depois de confirmar.
    #[serde(default)]
    pub email_required: bool,
}

pub const USERNAME_LEN: std::ops::RangeInclusive<usize> = 2..=32;
/// De quantos em quantos dias dá para trocar o `@`. O antigo fica guardado pelo mesmo tempo.
pub const USERNAME_EVERY_DAYS: i32 = 30;
pub const EMAIL_MAX_LEN: usize = 254;
/// Algarismos do código do e-mail.
pub const CODE_LEN: usize = 6;
/// O da senha esquecida é mais longo: ele é o único fator.
pub const RESET_CODE_LEN: usize = 8;
/// Quanto esperar para pedir outro código.
pub const CODE_RESEND_SECS: u64 = 60;
pub const PASSWORD_LEN: std::ops::RangeInclusive<usize> = 8..=128;

/// Normaliza o username: sem espaços nas pontas e em minúsculas.
pub fn normalize_username(raw: &str) -> String {
    raw.trim().to_lowercase()
}

/// Valida um username já normalizado.
pub fn validate_username(username: &str) -> Result<(), &'static str> {
    if !USERNAME_LEN.contains(&username.chars().count()) {
        return Err("o nome de usuário precisa ter de 2 a 32 caracteres");
    }
    if !username
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
    {
        return Err("o nome de usuário aceita só letras minúsculas, números, _ e .");
    }
    Ok(())
}

/// Valida um login já normalizado (com [`normalize_username`]): as mesmas regras do nome
/// público, e diferente dele.
pub fn validate_login(login: &str, username: &str) -> Result<(), &'static str> {
    if !USERNAME_LEN.contains(&login.chars().count()) {
        return Err("o login precisa ter de 2 a 32 caracteres");
    }
    if !login.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.')
    {
        return Err("o login aceita só letras minúsculas, números, _ e .");
    }
    if login == username {
        return Err("o login precisa ser diferente do nome de usuário, que todos veem");
    }
    Ok(())
}

/// Valida um e-mail já sem espaços nas pontas. Só a forma: que ele existe, quem prova é o código.
pub fn validate_email(email: &str) -> Result<(), &'static str> {
    const INVALID: &str = "esse e-mail não parece certo; confira se está completo";
    if email.len() > EMAIL_MAX_LEN {
        return Err("o e-mail pode ter até 254 caracteres");
    }
    // Só o que cabe num endereço simples: nada que o serviço de envio leia como nome ou lista.
    if !email.bytes().all(|b| b.is_ascii_graphic() && !b"<>()[]\\,;:\"".contains(&b)) {
        return Err(INVALID);
    }
    let Some((local, domain)) = email.split_once('@') else { return Err(INVALID) };
    let labels = domain.split('.').filter(|label| !label.is_empty()).count();
    let dots = domain.matches('.').count();
    if local.is_empty() || domain.contains('@') || dots == 0 || labels != dots + 1 {
        return Err(INVALID);
    }
    Ok(())
}

/// O e-mail para mostrar sem entregar: `nilo@exemplo.com` vira `ni***@ex***.com`.
pub fn mask_email(email: &str) -> String {
    let start = |part: &str| part.chars().take(2).collect::<String>();
    let (local, domain) = email.split_once('@').unwrap_or((email, ""));
    let (host, suffix) = domain.rsplit_once('.').unwrap_or((domain, ""));
    format!("{}***@{}***.{suffix}", start(local), start(host))
}

pub fn validate_password(password: &str) -> Result<(), &'static str> {
    if !PASSWORD_LEN.contains(&password.chars().count()) {
        return Err("a senha precisa ter de 8 a 128 caracteres");
    }
    Ok(())
}

/// O login para mostrar sem entregar: a janela pode estar sendo transmitida.
pub fn mask_login(login: &str) -> String {
    format!("{}***", login.chars().take(2).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_rules() {
        for ok in ["a@b.co", "nome.sobrenome+tag@sub.exemplo.com.br", "A_B-c@EXEMPLO.com"] {
            assert_eq!(validate_email(ok), Ok(()), "{ok}");
        }
        let max = format!("{}@b.co", "a".repeat(EMAIL_MAX_LEN - 5));
        assert!(validate_email(&max).is_ok());
        assert!(validate_email(&format!("a{max}")).unwrap_err().contains("254"));
        for bad in [
            "",
            "a",
            "a.b.co",
            "@b.co",
            "a@",
            "a@b",
            "a@.co",
            "a@b.",
            "a@b..co",
            "a@b@c.co",
            "a b@c.co",
            "a@b.co\n",
            "ação@b.co",
            "a@b.co,c@d.co",
            "Nome<a@b.co>",
        ] {
            assert!(validate_email(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn masked_email_keeps_only_a_hint() {
        assert_eq!(mask_email("nilo@exemplo.com"), "ni***@ex***.com");
        assert_eq!(mask_email("a@b.co"), "a***@b***.co");
        assert_eq!(mask_login("nilton"), "ni***");
        assert_eq!(mask_email("ana@mail.exemplo.com.br"), "an***@ma***.br");
    }

    #[test]
    fn bodies_of_old_apps_still_parse() {
        let login: LoginRequest =
            serde_json::from_str(r#"{"username":"ana","password":"x"}"#).unwrap();
        assert!(!login.two_factor);
        let register: RegisterRequest = serde_json::from_str(
            r#"{"login":"l","username":"ana","display_name":"Ana","password":"x"}"#,
        )
        .unwrap();
        assert_eq!(register.email, "");
        let new: RegisterRequest =
            serde_json::from_str(r#"{"login":"l","username":"ana","password":"x"}"#).unwrap();
        assert_eq!(new.display_name, "", "o app novo não o pede");
        // E o app novo com o servidor de antes do e-mail.
        let id = Uuid::nil();
        let auth: AuthResponse = serde_json::from_str(&format!(
            r#"{{"access_token":"t","expires_in":900,
                "user":{{"id":"{id}","username":"ana","display_name":"Ana"}}}}"#
        ))
        .unwrap();
        assert!(!auth.email_required);
    }

    #[test]
    fn username_rules() {
        assert_eq!(normalize_username("  Nilton "), "nilton");
        assert!(validate_username("nilton_c.1").is_ok());
        assert!(validate_username("a").is_err());
        assert!(validate_username(&"a".repeat(33)).is_err());
        assert!(validate_username("com espaço").is_err());
        assert!(validate_username("Maiuscula").is_err());
    }

    #[test]
    fn login_rules() {
        assert!(validate_login("meu.login_1", "nilton").is_ok());
        assert!(validate_login("a", "nilton").is_err());
        assert!(validate_login(&"a".repeat(33), "nilton").is_err());
        assert!(validate_login("com espaço", "nilton").is_err());
        assert!(validate_login("nilton", "nilton").is_err(), "igual ao nome público");
    }

    #[test]
    fn old_apps_still_send_username_to_login() {
        let req: LoginRequest =
            serde_json::from_str(r#"{"username":"ana","password":"x"}"#).unwrap();
        assert_eq!(req.login, "ana");
        let req: LoginRequest = serde_json::from_str(r#"{"login":"ana","password":"x"}"#).unwrap();
        assert_eq!(req.login, "ana");
    }

    #[test]
    fn password_rules() {
        assert!(validate_password("12345678").is_ok());
        assert!(validate_password("1234567").is_err());
    }
}
