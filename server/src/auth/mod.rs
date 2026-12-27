//! Autenticação: senha (Argon2), access token (JWT de 15 min) e refresh token rotativo.
//!
//! Fluxo:
//! 1. `register` / `login` validam os dados e, com o envio de e-mail ligado, mandam um código
//!    ([`code`]); o `verify` o confere e abre uma família de refresh tokens. Sem o envio, eles
//!    mesmos a abrem.
//! 2. O access token vai no corpo; o refresh vai num cookie `HttpOnly` com `Path=/auth`.
//! 3. `refresh` troca o refresh token por outro (rotação) e emite um access token novo.
//! 4. Rotas protegidas recebem o usuário pelo extrator [`AuthUser`].

pub mod code;
pub mod cookie;
pub mod device;
pub mod extract;
pub mod jwt;
pub mod password;
pub mod refresh;

pub use extract::AuthUser;
