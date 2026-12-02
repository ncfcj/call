# Aposentar o código de convite fixo

Status: ready-for-human
Prioridade: alta (1) — o código fixo deixa qualquer membro convidar sem prazo e contorna os convites gerados
Depende de: 01

## O que fazer

O código fixo (`guilds.invite_code`) continua valendo depois da 01, porque o app web congelado e
as versões antigas do desktop ainda o mostram a todos os membros. Com ele, um membro comum ainda
convida gente, e o convite nunca vence.

Decidir quando tirar:

- parar de mandar `invite_code` no `Guild` para quem não é dono nem moderador, ou tirá-lo da API;
- o `POST /invites/{code}` deixa de aceitar o código fixo;
- os scripts de teste que pedem para copiar o convite no app passam a gerar um convite.

## Como conferir

- Um código fixo antigo dá 404.

## Comments

### Triagem (02/12/2026)

Decisão do usuário: aposentar de vez, na versão 0.9.0. É remoção de funcionalidade, então MAJOR pela
regra; em 0.x, sobe o segundo número.

### Feito

- Migration `20261204000000_aposentar_codigo_fixo.sql` apaga a coluna `guilds.invite_code`.
- O `POST /invites/{code}` só aceita convites gerados; qualquer outro código dá 404.
- O campo `invite_code` continua no JSON do servidor, sempre vazio, porque os apps antigos exigem
  o campo. O `proto` o aceita ausente (`serde(default)`).
- A criação de servidor perdeu o laço de tentar de novo: não há mais código fixo para colidir.
- O web congelado não mostra mais a linha "Convite:" (ficaria vazia).
- Testes de integração e scripts de `scripts/` entram por um convite gerado (`invite_path` nos
  testes, `New-Invite` no `comum.ps1`). Teste novo: `scripts\teste-codigo-fixo.ps1`.
