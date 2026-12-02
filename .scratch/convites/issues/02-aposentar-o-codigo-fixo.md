# Aposentar o código de convite fixo

Status: needs-triage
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
