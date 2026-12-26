# Backlog priorizado

Levantamento de 02/12/2026, depois da v0.8.0; atualizado em 03/12, depois da v0.11.0, e em 08/12,
depois da v0.22.2. Reorganizado em 09/12, depois da v0.23.2, por urgência e importância.

Cada item cai num de quatro quadrantes, e o quadrante dá a linha `Prioridade:` da spec ou issue:

| Quadrante | Prioridade | O que fazer |
| --- | --- | --- |
| 1. Urgente e importante | Alta | Agora, antes de tudo |
| 2. Importante, não urgente | Média | Planejar; é onde fica a maior parte do trabalho |
| 3. Urgente, pouco importante | Média | Rápido: resolver de passagem, entre os itens grandes |
| 4. Nem urgente nem importante | Baixa | Depois, ou quando sobrar tempo |

- **Urgente:** já machuca alguém hoje, ou trava outros itens.
- **Importante:** segurança, qualidade da voz, o que se espera de um chat, ou base de outras
  funcionalidades.

Dentro de cada quadrante, a ordem é a ordem de ataque. O número só identifica o item (os
entregues não são reaproveitados). O que está como **[palpite]** é julgamento meu, para você
confirmar ou trocar.

## 1. Urgente e importante (Alta)

| # | O quê | Onde | Por que aqui |
| --- | --- | --- | --- |
| 43 | Tela em tempo real: tirar o atraso de mais de 1 s de quem assiste | `atraso-da-tela/spec.md` | Você pediu em 21/12, e o controle remoto (25) depende disso. Em seis issues, começando por medir o atraso no app; ready-for-agent |
| 17 | Chamada de vídeo: câmera nos canais de voz e na chamada privada | `chamada-de-video/spec.md` | O foco que você pediu em 09/12. Em quatro issues; a 01 (captura) está em andamento. O limite de câmeras por sala espera a subida de casa |
| 40 | O som dos outros apps abaixa na chamada com outra pessoa | `desktop-ajustes/issues/14` | Bug que quem usa sente em toda chamada a dois. needs-info: espera as linhas "Ducking:" do log.txt de quem reportou |
| 38 | Monitor externo do `/health`, com alerta | `servidor-em-casa/issues/07` | O servidor roda no PC de casa e hoje ninguém avisa se ele cair. needs-info: falta você escolher o serviço |
| 41 | E-mail na conta, código por e-mail na entrada e sessões que não caem sozinhas | `email-e-2fa/spec.md` | Segurança da conta, e você pediu alta. ready-for-agent; ordem: 02 (sessões), 01 (Resend e DNS, com você), 03 a 07 |
| 14 | `/health` conferindo o LiveKit | Plano de MVP, Fase 3 | Sem isso, o monitor do 38 não vê a voz caída; é pequeno [palpite] |
| 28 | Refatoração visual: as suas escolhas (tema, ordem na tela, fontes, "servidor" ou "grupo", HTML) | `refatoracao-visual/spec.md` | São decisões, não código, e travam a Fase 6 (15), o 29 e a aparência (23). needs-info [palpite] |
| 29 | Visual dos canais: contraste e textos (issue 2 da proposta) | `visual-dos-canais/spec.md` | Texto que hoje reprova no contraste (botão verde a 3,18:1); pequena e não espera a paleta [palpite] |
| 5 | Teste de aceite com cinco pessoas por 30 min (5c) | Plano de MVP, Fase 5 | Com o servidor em casa, é o que mostra se a subida aguenta; o limite de câmeras do vídeo (17) precisa desse número. Fora do código; com você |

## 2. Importante, não urgente (Média)

| # | O quê | Onde | Por que aqui |
| --- | --- | --- | --- |
| 25 | Controle remoto da tela, estilo TeamViewer | `acesso-a-tela-compartilhada/spec.md` | Você pediu para começar em 21/12; não depende mais do 18. alcance fechado em 21/12. Nexus pronto; permissão, mouse, teclado, corte e programas de administrador em ready-for-human; faltam os avisos dos limites do Windows. Em 26/12, também com só uma janela no ar; falta testar em dois PCs |
| 10 | Imagens no chat | `imagens-no-chat/spec.md` | A mais pedida num chat. Começa pelo ADR 0003 de armazenamento, no disco de casa, que também serve ao 33 |
| 33 | Arquivos no chat, com prazo menor que o das mensagens | `arquivos-no-chat/spec.md` | Divide a tabela, as rotas e o ADR com o 10; sai logo depois dele, ou junto. needs-triage |
| 9 | Perfil (sobre, avatar, estilo do nome) | `perfil/spec.md` | Reaproveita o pipeline seguro de imagem do 10; sai junto do nome exibido |
| 9 | Nome exibido editável nas Configurações; cadastro sem ele; trocar o `@` e o login | `nome-exibido/spec.md` | Junto do perfil; o login separado já saiu na v0.23.0. needs-triage |
| 32 | App na bandeja do sistema: abrir o Call e sair da conta pelo ícone perto do relógio | `bandeja-do-sistema/spec.md` | Pedido seu; sem ela, fechar a janela perde mensagens e chamadas. needs-triage; fase 1 só o ícone e o menu. O sair da conta segue o 41 |
| 42 | Som de mensagem nova | `som-de-mensagem/spec.md` | Pedido seu em 21/12. A 01 (o som e os interruptores) sai na v0.28.0 e espera o teste no Windows; a 02 (som próprio e silenciar) é needs-triage |
| 44 | Contador de tempo da chamada | `contador-da-chamada/spec.md` | Pedido seu em 22/12. Sai na v0.28.0 e espera o teste no Windows |
| 45 | Ausente na chamada ("volto logo"), pelo botão ou com o PC parado | `status-ausente/spec.md` | Pedido seu em 25/12. Pronto no código, sai na v0.32.0; faltam o deploy do servidor e o teste no Windows |
| 46 | Música na sala: um player com fila, tocando para todos | `musica-na-sala/spec.md` | Pedido seu em 26/12. Pronto no código com os arquivos do grupo, sai na v0.33.0; faltam o deploy do servidor, o teste no Windows e escolher outras fontes (Audius, rádios) |
| 20 | Quadro de áudios: sons do servidor tocados para todos na chamada | `sons-do-servidor/spec.md` | Pedido seu em 24/12, no lugar da mesa de sons antiga. Spec refeita para o Nexus, em três etapas, todas feitas; faltam o deploy do servidor, a versão 0.31.0 e o teste com dois PCs |
| 34 | Links no chat | `links-no-chat/spec.md` | Pequena e esperada em qualquer chat. needs-triage |
| 29 | Visual dos canais: o resto (tokens, estados, ícones, o bloco da chamada) | `visual-dos-canais/spec.md` | Depois das escolhas do 28; o bloco já nasce pronto para o vídeo. needs-triage |
| 15 | Resto da Fase 6 (inventário, tema, layout, estados, detalhes) | Plano de MVP, Fase 6 | Segue as escolhas do 28, que é a 6b e a 6c |
| 7 | Instalador assinado | `assinatura-do-instalador/spec.md` | Tira o aviso do SmartScreen de quem instala; tem o custo do certificado |
| 16 | Decidir o nível de criptografia (Fase 7) | Plano de MVP, Fase 7 | Decisão sua; pesa mais quando imagens e arquivos estiverem guardados no seu disco |
| 42 | App para Android: chat e avisos, depois voz, ver tela e câmeras, câmera e tela do celular | `app-android/spec.md` | Pedido seu em 22/12. Usa a mesma mídia do desktop, então rende mais com a v0.27 estável. needs-triage; começa por protótipos num celular de verdade [palpite] |
| 36 | Avaliar um API gateway (ou proxy com WAF) | `api-gateway/spec.md` | O túnel do Cloudflare já cobre parte; sobe para alta se o app abrir para fora do grupo. Termina num ADR |

## 3. Urgente, pouco importante: rápido, de passagem (Média)

| # | O quê | Onde | Por que aqui |
| --- | --- | --- | --- |
| — | Fechar o clique fora do lugar ao trocar a resolução | `desktop-ajustes/issues/10` | Não reproduz desde a v0.14.1; só falta você fechar |
| 11 | Chamada privada: a duração no registro da chamada atendida | `chamada-privada/issues/03` | Sobra pequena e pronta para o agente; o resto da 03 saiu na v0.16.0 |
| 30 | Medidor do microfone fora da chamada | `limiar-do-microfone/issues/03` | O "Testar microfone" já cobre quase tudo; decidir se ainda vale ou se fecha [palpite] |

## 4. Nem urgente nem importante (Baixa)

| # | O quê | Onde | Por que aqui |
| --- | --- | --- | --- |
| 18 | Compartilhamento de tela: perfis, miniaturas e atalho | `compartilhamento-de-tela/issues/03` | A tela já funciona; são extras. needs-triage. O som do computador (02) foi pedido em 26/12 e está pronto, à espera do teste entre dois PCs |
| 27 | Métricas, alertas e painel; trocar o `chrono` | Plano de MVP, Fase 3 e "Pendências conhecidas" | O 38 cobre o alerta que importa; o painel da voz (Grafana) já existe no PC |
| 39 | Observabilidade com o Elastic | `servidor-em-casa/issues/11` | Os logs já saíram pelo Loki (24 h, LEIA.md 7.7); restam os alertas e as métricas do banco e do PC. needs-triage |
| 19 | Mensagens de voz | `mensagens-de-voz/spec.md` | Depende do armazenamento e dos anexos (10 e 33) |
| 35 | Chamada privada direta (P2P) | `chamada-p2p/spec.md` | Com o LiveKit em casa, a chamada a dois já não custa nada a mais; o ganho é privacidade. needs-triage |
| 22 | Clipes de áudio | `clipes-de-audio/spec.md` | Opcional e desligado por padrão |
| 23 | Aparência | `aparencia/spec.md` | Só cosmético; depois do 28 |
| 24 | Seleção de idioma | `selecao-de-idioma/spec.md` | Depois da Fase 6, para não traduzir texto que vai mudar |
| 31 | Chamada privada: o toque que quem liga escolhe | `chamada-privada/issues/04` | Pede upload de áudio e moderação para um ganho pequeno. needs-triage |
| 26 | Jogo remoto | `jogo-remoto/spec.md` | Depois do 25; o maior de todos |
| 37 | Repositório privado | `repo-privado/spec.md` | Decisão sua, sem pressa; quebra a atualização do app se for feita sem preparo |

Esperando você: o amigo sem áudio (issue 06 de `desktop-ajustes`) esperava o
`%APPDATA%\Call\log.txt` dele.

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
- **Melhorias na tela 03:** menos CPU para assistir, com a camada pelo tamanho do bloco (v0.22.3).
- **Nome de login:** o login separado do `@` público, com o `@` novo nas contas antigas (v0.23.0).
