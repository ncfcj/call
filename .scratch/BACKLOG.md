# Backlog priorizado

Levantamento de 02/12/2026, depois da v0.8.0; atualizado em 03/12, depois da v0.11.0, e em 08/12,
depois da v0.22.2. O número é a ordem sugerida para atacar (os números dos itens entregues não foram
reaproveitados). A prioridade também está na linha `Prioridade:` de cada spec ou issue.

- **Alta:** segurança, qualidade da voz ou base de outras funcionalidades.
- **Média:** melhora clara, sem urgência.
- **Baixa:** grande demais para o ganho agora, ou depende de outra coisa.

## Pendente

| # | Prioridade | O quê | Onde | Observação |
| --- | --- | --- | --- | --- |
| 5 | Alta | Teste de aceite com cinco pessoas por 30 min (5c) | Plano de MVP, Fase 5 | Fora do código; com você |
| 7 | Média | Instalador assinado | `assinatura-do-instalador/spec.md` | Custo do certificado |
| 9 | Média | Perfil (sobre, avatar, estilo do nome) | `perfil/spec.md` | Sai junto do nome exibido editável (`nome-exibido/spec.md`) |
| 9 | Média | Nome exibido editável nas Configurações; cadastro sem ele; trocar o `@` e o login | `nome-exibido/spec.md` | needs-triage; junto do perfil. O cadastro com login e `@` já saiu na v0.23.0 |
| 10 | Média | Imagens no chat | `imagens-no-chat/spec.md` | Reescrita em 09/12 para o disco de casa; antes, o ADR 0003 de armazenamento (o mesmo dos arquivos) |
| 11 | Média | Chamada privada: a duração no registro da chamada atendida | `chamada-privada/issues/03` | O resto da 03 saiu na v0.16.0 |
| 14 | Média | `/health` conferindo o LiveKit | Plano de MVP, Fase 3 | O Postgres já é conferido |
| 15 | Média | Resto da Fase 6 (inventário, tema, layout, estados, detalhes) | Plano de MVP, Fase 6 | A parte do 6d que estava no handoff saiu na v0.18.1 |
| 16 | Média | Decidir o nível de criptografia (Fase 7) | Plano de MVP, Fase 7 | Decisão sua |
| 17 | Baixa | Chamada de vídeo: câmera nos canais de voz e na chamada privada | `chamada-de-video/spec.md` | needs-triage; reescrita em 08/12 sobre a tela (simulcast, camada pelo bloco). Falta medir a subida do servidor de casa |
| 18 | Baixa | Compartilhamento de tela: som do computador; perfis, miniaturas e atalho | `compartilhamento-de-tela/issues/02` e `03` | needs-triage; a 01 saiu na v0.18.0 |
| 19 | Baixa | Mensagens de voz | `mensagens-de-voz/spec.md` | Depois do 10 |
| 20 | Baixa | Sons do servidor | `sons-do-servidor/spec.md` | |
| 22 | Baixa | Clipes de áudio | `clipes-de-audio/spec.md` | |
| 23 | Baixa | Aparência | `aparencia/spec.md` | Depois do tema da Fase 6 |
| 24 | Baixa | Seleção de idioma | `selecao-de-idioma/spec.md` | Depois da Fase 6 |
| 25 | Baixa | Acesso à tela compartilhada | `acesso-a-tela-compartilhada/spec.md` | Depois do 18 |
| 26 | Baixa | Jogo remoto | `jogo-remoto/spec.md` | Depois do 25 |
| 27 | Baixa | Métricas, alertas e painel; trocar o `chrono` | Plano de MVP, Fase 3 e "Pendências conhecidas" | O painel da voz (Grafana) já existe no PC |
| — | Média (sugerida) | Visual dos canais de texto e de voz (revisão pelas regras do Hallmark) | `visual-dos-canais/spec.md` | needs-triage; parte da Fase 6 (15). O tema e as fontes vêm da spec da refatoração visual |
| — | Média | Medidor do microfone fora da chamada | `limiar-do-microfone/issues/03` | needs-triage |
| — | A definir | Chamada privada: o toque que quem liga escolhe | `chamada-privada/issues/04` | needs-triage |
| — | Alta | E-mail na conta, código por e-mail na entrada e sessões que não caem sozinhas | `email-e-2fa/spec.md` | ready-for-agent (triada em 09/12). Ordem: 02 (sessões, sem depender do e-mail), 01 (conta no Resend e DNS, com você), 03 a 07 |
| — | Média (sugerida) | App na bandeja do sistema: abrir o Call e sair da conta pelo ícone perto do relógio | `bandeja-do-sistema/spec.md` | needs-triage; ampliada em 09/12 a pedido seu. Fase 1 só o ícone e o menu; o X esconder na bandeja é palpite (Fase 2). O sair da conta segue a spec de sessão e 2FA |
| — | A definir | Arquivos no chat, com prazo menor que o das mensagens | `arquivos-no-chat/spec.md` | needs-triage; a spec sugere média, junto do 10. Divide com o 10 o ADR de armazenamento, agora no disco de casa |
| — | A definir | Links no chat | `links-no-chat/spec.md` | needs-triage; a spec sugere média |
| — | A definir | Chamada privada direta (P2P) | `chamada-p2p/spec.md` | needs-triage |
| — | A definir | Avaliar um API gateway (ou proxy com WAF) contra ataques | `api-gateway/spec.md` | Avaliação que termina num ADR; needs-triage |
| — | A definir | Refatoração visual: tema, ordem na tela, fontes; notas de HTML em perfis e grupos com proteção contra XSS | `refatoracao-visual/spec.md` | needs-info: opções com recomendação, esperando você escolher. É a direção da Fase 6 (15); a issue 05 de `visual-dos-canais` e a `aparencia` dependem dela |
| — | A definir | Repositório privado | `repo-privado/spec.md` | Decisão sua, sem pressa |
| — | A definir | Servidor em casa: monitor do `/health` e destino dos erros; observabilidade com o Elastic | `servidor-em-casa/issues/07` e `11` | 07 espera você escolher o monitor (needs-info); 11 needs-triage |

Esperando você: o clique fora do lugar ao trocar a resolução (issue 10 de `desktop-ajustes`) não
reproduz desde a v0.14.1; falta você fechar. O amigo sem áudio (issue 06 de `desktop-ajustes`)
esperava o `%APPDATA%\Call\log.txt` dele.

## Feito

- **Fases 0 a 4:** monorepo, autenticação, servidores, chat de texto, voz, deploy e app desktop.
- **Ajustes do desktop (01 a 09):** Tab no login, copiar texto, volume por pessoa, chiado,
  Configurações, log de voz, dispositivo salvo, tamanho mínimo da janela e voz com bolinhas.
- **Novidades da versão (01 a 03):** changelog na release, tela de atualização e modal de
  novidades.
- **Governança (01 a 07):** cargos, expulsar, timeout, remover da chamada, restrições de canal,
  moderação no desktop e opções do servidor com transferência de titularidade.
- **Convites 01:** convites gerados de uso único ou com prazo (v0.8.0).
- **Convites 02:** o código fixo de cada servidor aposentado (v0.9.0).
- **Limites 01:** limite de frequência nos eventos do WebSocket (v0.9.1).
- **Limiar do microfone (01 e 02):** modo de entrada, sensibilidade e teste do microfone (v0.10.0).
- **Atualização silenciosa 01:** sem a janela do instalador, baixada antes e instalada ao fechar
  (v0.11.0).
- **Amizades e mensagens privadas (01 a 03):** pedidos e lista de amigos (v0.12.0), conversas
  privadas (v0.13.0) e não lidas com o ponto no ícone (v0.14.0).
- **Chamada privada (01 e 02):** no servidor (v0.15.0) e no desktop (v0.16.0); volume, faixa
  redimensionável e atalhos para a voz (v0.17.0). Da 03, a chamada perdida e a atendida.
- **Servidor em casa (01 a 06, 08 a 10 e 12):** domínio no Cloudflare, cadastro fechado fora do
  Render (v0.17.1), WSL e Docker, compose de produção, túnel, backup diário, o app apontando para
  `callserver.com.br` (v0.17.2), a migração e a virada: o servidor saiu da nuvem e roda no PC do
  dono, com o LiveKit e o painel da voz. O deploy vem pelo GitHub.
- **Compartilhamento de tela 01:** a tela, sem som (v0.18.0).
- **Teclado e foco 01 (6d):** Esc e clique fora fecham os diálogos; restrições e adicionar servidor
  como modais (v0.18.1).
- **Convites 03:** ativos, histórico, observação e revogar (v0.19.0).
- **Sons de entrada e saída 01:** o padrão e o de cada pessoa (v0.20.0).
- **Cancelamento de ruído (01 e 02):** investigação e os três modos, com o RNNoise no Avançado
  (v0.21.0).
- **Melhorias na tela (01 e 02):** teto na resolução da fonte e nomes no diálogo (v0.21.2); quem
  assiste escolhe a resolução (v0.22.0).
- **Ajustes do desktop (11 a 13):** saída do Windows pelo módulo novo do WebRTC (v0.21.1),
  dispositivos de volta na aba Áudio (v0.22.1) e o som dos outros apps sem baixar na chamada
  (v0.22.2).
- **Nome de login:** o login separado do `@` público, com o `@` novo nas contas antigas (v0.23.0).
