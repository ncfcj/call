# Backlog priorizado

Levantamento de 02/12/2026, depois da v0.8.0; atualizado em 03/12, depois da v0.11.0. O número é a ordem sugerida para atacar. A
prioridade também está na linha `Prioridade:` de cada spec ou issue.

- **Alta:** segurança, qualidade da voz ou base de outras funcionalidades.
- **Média:** melhora clara, sem urgência.
- **Baixa:** grande demais para o ganho agora, ou depende de outra coisa.

## Pendente

| # | Prioridade | O quê | Onde | Observação |
| --- | --- | --- | --- | --- |
| 4 | Alta | Amizades e mensagens privadas | `mensagens-privadas/issues/01` a `03` | Triada em 03/12: só entre amigos (ADR 0001), tela de Amigos e ponto no ícone |
| 5 | Alta | Teste de aceite com cinco pessoas por 30 min (5c) | Plano de MVP, Fase 5 | Fora do código; com você |
| 6 | Média | Teclado e foco (6d): Esc fecha os diálogos; restrições do canal como modal; adicionar servidor fecha na engrenagem | Plano de MVP, Fase 6 | Pendências do handoff. Sem issue ainda |
| 7 | Média | Instalador assinado | `assinatura-do-instalador/spec.md` | Custo do certificado |
| 9 | Média | Perfil (sobre, avatar, estilo do nome) | `perfil/spec.md` | |
| 10 | Média | Imagens no chat | `imagens-no-chat/spec.md` | Antes, o ADR de armazenamento de arquivos |
| 11 | Média | Chamada privada | `chamada-privada/spec.md` | Depois do 4 |
| 12 | Média | Cancelamento de ruído | `cancelamento-de-ruido/spec.md` | Solução em discussão na spec |
| 14 | Média | `/health` conferindo o Postgres e o LiveKit | Plano de MVP, Fase 3 | |
| 15 | Média | Resto da Fase 6 (inventário, tema, layout, estados, detalhes) | Plano de MVP, Fase 6 | |
| 16 | Média | Decidir o nível de criptografia (Fase 7) | Plano de MVP, Fase 7 | Decisão sua |
| 17 | Baixa | Chamada de vídeo | `chamada-de-video/spec.md` | |
| 18 | Baixa | Compartilhamento de tela | `compartilhamento-de-tela/issues/01` a `03` | Triada em 05/12: vem antes do 17 |
| 19 | Baixa | Mensagens de voz | `mensagens-de-voz/spec.md` | Depois do 10 |
| 20 | Baixa | Sons do servidor | `sons-do-servidor/spec.md` | |
| 21 | Baixa | Sons de entrada e saída | `sons-de-entrada-e-saida/spec.md` | Depois do 20 |
| 22 | Baixa | Clipes de áudio | `clipes-de-audio/spec.md` | |
| 23 | Baixa | Aparência | `aparencia/spec.md` | Depois do tema da Fase 6 |
| 24 | Baixa | Seleção de idioma | `selecao-de-idioma/spec.md` | Depois da Fase 6 |
| 25 | Baixa | Acesso à tela compartilhada | `acesso-a-tela-compartilhada/spec.md` | Depois do 18 |
| 26 | Baixa | Jogo remoto | `jogo-remoto/spec.md` | Depois do 25 |
| 27 | Baixa | Métricas, alertas e painel; trocar o `chrono` | Plano de MVP, Fase 3 e "Pendências conhecidas" | |
| — | A definir | Avaliar um API gateway (ou proxy com WAF) contra ataques | `api-gateway/spec.md` | Avaliação que termina num ADR; needs-triage |

Esperando informação: o amigo sem áudio (issue 06 de `desktop-ajustes`) espera o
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
- **Convites 03:** observação, convites ativos com revogar, histórico de 30 dias e o aviso com
  o código (v0.19.0).
- **Limites 01:** limite de frequência nos eventos do WebSocket (v0.9.1).
- **Limiar do microfone (01 a 03):** modo de entrada, sensibilidade e teste do microfone (v0.10.0).
- **Atualização silenciosa 01:** sem a janela do instalador, baixada antes e instalada ao fechar
  (v0.11.0).
