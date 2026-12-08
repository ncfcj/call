//! Autenticação: corpos de REST e regras de validação.
//!
//! As regras ficam aqui para o client validar o formulário com as mesmas regras do servidor.
//! O servidor sempre valida de novo.

use serde::{Deserialize, Serialize};

use crate::UserId;

/// Usuário como os outros o veem. Nunca inclui o hash da senha nem o login: o `username` é o
/// nome público (`@nome`), e o login é só da pessoa.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: UserId,
    pub username: String,
    pub display_name: String,
}

/// `POST /auth/register`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRequest {
    /// O nome de login, privado. Precisa ser diferente do `username`.
    #[serde(default)]
    pub login: String,
    /// O nome público (`@nome`).
    pub username: String,
    pub display_name: String,
    pub password: String,
    /// Código de convite do Call (não o de um servidor), se a instalação exigir.
    #[serde(default)]
    pub invite_code: Option<String>,
}

/// `POST /auth/login`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    /// O nome de login. Os apps antigos mandam `username`, e o servidor aceita os dois: nas
    /// contas de antes do login separado, o nome público antigo virou o login.
    #[serde(alias = "username")]
    pub login: String,
    pub password: String,
}

/// Resposta de register, login e refresh. O refresh token vai num cookie `HttpOnly`, nunca no corpo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthResponse {
    pub access_token: String,
    /// Segundos até o `access_token` expirar.
    pub expires_in: u64,
    pub user: User,
}

pub const USERNAME_LEN: std::ops::RangeInclusive<usize> = 2..=32;
pub const DISPLAY_NAME_LEN: std::ops::RangeInclusive<usize> = 1..=64;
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

pub fn validate_display_name(display_name: &str) -> Result<(), &'static str> {
    if !DISPLAY_NAME_LEN.contains(&display_name.trim().chars().count()) {
        return Err("o nome de exibição precisa ter de 1 a 64 caracteres");
    }
    Ok(())
}

pub fn validate_password(password: &str) -> Result<(), &'static str> {
    if !PASSWORD_LEN.contains(&password.chars().count()) {
        return Err("a senha precisa ter de 8 a 128 caracteres");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn display_name_and_password_rules() {
        assert!(validate_display_name("Nilton Costa").is_ok());
        assert!(validate_display_name("   ").is_err());
        assert!(validate_password("12345678").is_ok());
        assert!(validate_password("1234567").is_err());
    }
}
