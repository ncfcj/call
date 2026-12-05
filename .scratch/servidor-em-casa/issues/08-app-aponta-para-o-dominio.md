# O app desktop passa a usar o domínio, com a release na virada

Status: needs-triage
Tipo: código (`desktop/src/main.rs`); a release é pedida pelo dono durante a virada
Blocked by: 01

## Por quê

Na virada de uma vez (decisão 8 da spec), o Render é abandonado. Por isso, não há a fase em que o
domínio aponta para o Render. O app troca de endereço numa release publicada no meio da virada,
depois de o PC estar no ar e testado.

O plano original publicava a release dias antes, com o domínio ainda no Render. Assim a virada seria
só DNS, e a volta também. Sem essa fase, a volta é simples até a release sair (basta reativar o
Render, e nenhum amigo viu nada). Depois da release, voltar pede outra release ou o domínio no Render.

## O que fazer

- No código:
  - `DEFAULT_API_URL = "https://callserver.com.br"`;
  - o comentário dizendo que o domínio é do dono e que mudar o servidor não exige release.
- Versão: PATCH.
- O PR pode entrar antes da virada. A release só sai no passo da issue 10, com o pedido do dono.

## Como conferir

- Antes da release, o app instalado, aberto com `CALL_API_URL=https://callserver.com.br`, entra,
  conversa e liga no PC.
- Depois da release, o app atualizado entra sem a variável.
- Um app já logado na versão anterior continua logado depois de atualizar: na primeira abertura, a
  sessão salva no Cofre de Credenciais para o endereço do Render passa para o novo
  (`session::load_or_move`), e os refresh tokens vieram do Neon no dump.

## Comments

### Mudou em 05/12/2026

O dono abandona o Render e vira de uma vez. Saíram os passos no painel do Render e o CNAME para o
Render, e a release passou para dentro da virada (issue 10).
