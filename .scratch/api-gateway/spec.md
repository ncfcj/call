# API gateway na frente do servidor

Status: wontfix (descartada pelo Nilton em 31/12/2026)
Prioridade: média (36; importante, não urgente) — o túnel do Cloudflare já cobre parte; sobe para alta se o app abrir para fora do grupo de amigos ou se houver um ataque de verdade
Depende de: nada. O resultado é um ADR em `docs/adr/`, e não código.
Mexe com: `limites` (os limites de hoje), o deploy (`render.yaml` e `deploy/`), `nome-de-login`
(ataque à senha).

## Pergunta

Vale pôr um API gateway (ou um proxy com WAF) na frente do `call-server` para nos proteger de
ataques? E, se valer, qual, a que custo e com que efeito na latência e no WebSocket?

A spec é uma **avaliação**. Termina numa decisão registrada em ADR: adotar (com qual opção),
adiar (com o gatilho que reabre a questão) ou recusar.

## O que já temos

O gateway só compensa pelo que acrescentar a isto:

- **Na hospedagem:** o Render passa as requisições pelo Cloudflare dele, que sobrescreve o
  `cf-connecting-ip` (`CLIENT_IP_HEADER`). A proteção desse Cloudflare contra DDoS não é
  configurável por nós. Na VM (`deploy/`), o Caddy faz o TLS e o proxy reverso, sem limites.
- **Limites no servidor** (`server/src/limit.rs`):
  - por IP, no login, no cadastro e no refresh;
  - por usuário, no ticket do WebSocket, nas mensagens, no token de voz, nos eventos do WebSocket,
    nos pedidos de amizade e na criação de servidores, canais e convites.
  - Ficam em memória: valem por instância e somem num restart (é o `shortcut` anotado no arquivo).
- **Origem:** CORS só para o `WEB_ORIGIN`, e 403 para um `Origin` de fora, também no WebSocket.
  Isso barra outro site no navegador, mas não um script, que manda o `Origin` que quiser.
- **Contas:**
  - Argon2 nas senhas;
  - access token curto e refresh em cookie;
  - cadastro aberto, sem código de convite desde 25/12/2026;
  - login com tempo igual para nome existente e inexistente.
- **Corpo das requisições:** validação por rota, mais o limite padrão do axum para JSON.
- **Voz:** vai direto ao LiveKit Cloud, fora do caminho da API. Um gateway não a protegeria.

## Ameaças a pesar

Para cada uma, dizer se o que já temos basta, se o gateway resolve, ou se nenhum dos dois resolve:

1. **Inundação de requisições na API (DDoS de camada 7)**, de muitos IPs: o limite por IP não
   segura, e cada requisição ainda chega ao processo.
2. **Ataque à senha distribuído** (credential stuffing). O limite por IP atrasa quem usa um IP só.
   A raiz é a do `nome-de-login`.
3. **Muitas conexões WebSocket abertas e paradas**, ocupando memória e conexões do Postgres.
4. **Varredura e exploração automática** (caminhos conhecidos, injeção em parâmetros): o que um WAF
   com regras OWASP pegaria e o servidor já recusa sozinho.
5. **Abuso com conta válida** (spam, varrer nomes): é por usuário, e o gateway não enxerga o usuário
   sem validar o JWT.
6. **Várias instâncias do servidor:** os limites em memória deixam de valer no total. Hoje é uma
   instância só.

## Opções

| | O que é | A favor | Contra |
| --- | --- | --- | --- |
| A | Nada novo: reforçar no próprio servidor (camadas do `tower`: tempo máximo por requisição, limite de concorrência, teto de conexões WebSocket por usuário e no total) | Sem custo, sem salto a mais, testável no `cargo test` | Cada requisição de um ataque ainda chega ao processo |
| B | Cloudflare num domínio nosso, na frente do Render ou da VM (proxy, WAF e regras de limite) | DDoS e WAF gerenciados, cache da página web, plano grátis | Exige domínio próprio; as regras de limite do plano grátis são poucas (conferir); mais um painel |
| C | Gateway gerenciado (AWS API Gateway, Kong Konnect e parecidos) | Limites, chaves e métricas centralizados | Custo mensal; o WebSocket longo é caro ou limitado nesses serviços; latência a mais; dependência de fornecedor |
| D | Gateway próprio na VM (Caddy com plugin de limite, Traefik, Envoy ou Kong) | Controle total, sem custo de licença | Mais um serviço para manter e atualizar; não ajuda no plano do Render; o DDoS de volume chega à VM do mesmo jeito |

A e B não se excluem: o reforço no servidor vale com ou sem um proxy na frente.

## Critérios para decidir

- **Proteção acrescentada** em cada ameaça acima, comparada ao que já temos.
- **Custo** por mês hoje (o Render grátis) e com mais usuários.
- **Latência:** o salto a mais em cada requisição e no início do WebSocket, medido.
- **WebSocket:** a conexão longa precisa passar sem ser cortada (tempo limite do proxy, heartbeat
  de 20 s).
- **IP de verdade:** o servidor precisa continuar recebendo o IP de quem chamou, num header que só
  o proxy escreve (o mesmo cuidado do `CLIENT_IP_HEADER`).
- **Operação:** quem configura, onde ficam as regras (de preferência no git) e como se testa local.
- **Saída:** o quanto custa voltar atrás.

## Como avaliar

1. **Modelo de ameaças** curto, com as seis acima e o que mais aparecer, e o efeito de cada uma
   hoje (indisponível, conta tomada, custo).
2. **Medir o que já temos**, com uma ferramenta de carga (`oha` ou `k6`) contra um servidor local:
   - uma rajada de login de vários IPs simulados (header confiável);
   - muitas conexões WebSocket abertas;
   - requisições lentas (slowloris).

   Anotar onde o servidor cede: CPU, pool do Postgres, memória.
3. **Conferir as opções B e C** nos documentos oficiais: o que o plano grátis cobre, o suporte a
   WebSocket e o preço. Anotar a data, porque muda.
4. **Se B ficar na frente**, um teste com o domínio próprio, para medir a latência e o WebSocket
   pelo proxy.
5. **Escrever o ADR** com a decisão, as medidas e o gatilho para rever. Exemplos de gatilho:
   - abrir o cadastro sem convite (aconteceu em 25/12/2026);
   - passar de N usuários;
   - a segunda instância do servidor;
   - um incidente.

## Fora do escopo

- Proteger o LiveKit (é do LiveKit Cloud).
- Implementar o gateway: se a decisão for adotar, vira issues próprias em `issues/`.
- Os limites por usuário, que continuam no servidor de qualquer jeito.

## Pronto quando

- O ADR está em `docs/adr/`, com a decisão e as medidas que a sustentam.
- Se a decisão for adotar algo, ou reforçar o servidor (opção A), as issues estão em `issues/`
  com `Status: needs-triage`.
