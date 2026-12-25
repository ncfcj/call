# Cadastro fechado fora do Render

Status: resolved
Tipo: código (`server/src/config.rs`)
Blocked by: nenhuma

## O problema

Hoje o `SIGNUP_CODE` só é obrigatório quando existe `RENDER_EXTERNAL_URL`. No PC essa variável não
existe: esquecer o `SIGNUP_CODE` no `call.env` abre o cadastro para qualquer um na internet.

## O que fazer

- Exigir o `SIGNUP_CODE` também quando alguma origem do `WEB_ORIGIN` começa com `https://`, ou seja,
  sempre que o servidor está publicado. Em desenvolvimento (origens `http://localhost`) continua
  opcional.
- Um teste em `config.rs` para cada caso: `https` sem código falha com mensagem clara; `http`
  local sem código passa.
- Versão: PATCH (reforço de segurança; o Render já define o código).

## Como conferir

- `cargo test -p call-server config` passa.
- Subir local com `WEB_ORIGIN=https://exemplo.test` e sem `SIGNUP_CODE` falha com "defina
  SIGNUP_CODE".

## Comments

### Desfeito em 25/12/2026

- O Nilton pediu o cadastro aberto: o `SIGNUP_CODE` saiu do servidor, dos apps e do deploy, e o
  script de teste desta issue saiu junto. O que segura o abuso é o limite de cadastros por IP
  (`server/src/limit.rs`).

### Feito

- `Config::from_vars` exige o `SIGNUP_CODE` quando alguma origem do `WEB_ORIGIN` é `https://`. O
  Render continua coberto, porque a origem dele vem do `RENDER_EXTERNAL_URL`, que é https.
- Teste em `config.rs` (uma origem https numa lista com `http://localhost`) e o script
  `scripts\teste-cadastro-fechado.ps1`, que roda o binário sem banco.
- Versão 0.17.1 (PATCH: reforço de segurança; o Render já define o código).
