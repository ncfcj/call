# Cadastro fechado fora do Render

Status: needs-triage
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
