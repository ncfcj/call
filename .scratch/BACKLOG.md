# Backlog

Revisado em 31/12/2026, com a v0.34.0 publicada e a 0.35.0 pronta na `main`. Aqui fica só o que falta
fazer. O que já saiu está no `CHANGELOG.md`, nos PRs e nas specs com `Status: resolved`.

O número identifica o item e não é reaproveitado. A coluna "Sugestão" é do agente e espera a decisão do
Nilton: **fazer**, **depois** (vale, sem pressa) ou **descartar**.

## Conversas

| # | O quê | Onde | Sugestão |
| --- | --- | --- | --- |
| 10 | Imagens no app Android: ver e enviar. O servidor e o Windows estão no PR 247 | `imagens-no-chat/spec.md` | Fazer: até lá o celular mostra `[imagem]` |
| 34 | Links clicáveis nas mensagens | `links-no-chat/spec.md` | Fazer: pequeno e esperado em qualquer chat |
| 52 | Editar e apagar as próprias mensagens | sem spec; Plano de MVP, "Pendências conhecidas" | Fazer: hoje não há como apagar nem uma imagem enviada por engano |
| 33 | Arquivos no chat, com prazo menor que o das mensagens | `arquivos-no-chat/spec.md` | Fazer, depois das imagens |
| 47 | Som de mensagem: silenciar uma conversa ou um grupo, e escolher o som | `som-de-mensagem/issues/02` | Fazer só o silenciar |
| 19 | Mensagens de voz, de até 1 minuto | `mensagens-de-voz/spec.md` | Depois |

## Chamada, tela e som

| # | O quê | Onde | Sugestão |
| --- | --- | --- | --- |
| 17 | Escolher a câmera e a qualidade nas Configurações | `chamada-de-video/issues/03` | Fazer: não há opção para quem tem duas câmeras |
| 11 | A duração no registro da chamada privada atendida | `chamada-privada/issues/03` | Fazer: pequeno |
| 43 | Assistir a tela sem a imagem passar pela memória, da decodificação ao desenho | `atraso-da-tela/spec.md`, item 5 | Depois, se o atraso medido no uso real pedir |
| 25 | Controle remoto, segunda versão: copiar e colar entre os dois PCs, e o cursor sem o atraso do vídeo | `acesso-a-tela-compartilhada/spec.md` | Depois |
| 46 | Música na sala: playlists salvas e ouvir no Android | `musica-na-sala/spec.md` | Depois |
| 54 | Música na sala: Audius e rádios como fontes | `musica-na-sala/spec.md` | Descartar: o YouTube já cobre |
| 55 | Limite de câmeras por sala, conforme a internet do servidor | `chamada-de-video/issues/04` | Descartar: ninguém chegou perto do limite |
| 18 | Atalho global para parar de transmitir | `compartilhamento-de-tela/issues/03` | Descartar: a barra no alto da tela já faz isso |
| 30 | Medidor do microfone sempre ligado nas Configurações | `limiar-do-microfone/issues/03` | Descartar: o "Testar microfone" cobre |
| 22 | Clipes de áudio: salvar os últimos segundos da chamada | `clipes-de-audio/spec.md` | Descartar |
| 31 | O toque de espera que quem liga ouve, escolhido por quem recebe | `chamada-privada/issues/04` | Descartar: muito trabalho para pouco ganho |
| 26 | Jogo remoto com controle, estilo Parsec | `jogo-remoto/spec.md` | Descartar: o maior de todos, e pede driver no Windows |

## Conta, visual e Android

| # | O quê | Onde | Sugestão |
| --- | --- | --- | --- |
| 42 | Android: avisos de mensagem e de chamada com o app fechado (push) | `app-android/spec.md`, etapa 1 | Fazer: sem isso o celular não toca. Depende de o Nilton criar o projeto no Firebase |
| 48 | Trocar o nome exibido, o `@` e o login; cadastro sem o nome exibido | `nome-exibido/spec.md` | Fazer: hoje ninguém consegue trocar |
| 15 | Lembrar o tamanho e a posição da janela | Plano de MVP, Fase 6 (6c) | Fazer: pequeno |
| 56 | Android: o que só existe no desktop (gestão do grupo) e tablets | `app-android/spec.md`, etapa 6 | Depois |
| 9 | Estilo do nome: fonte, cor e sublinhado | `perfil/spec.md` | Descartar |
| 23 | Cada um escolher as cores e as fontes do próprio app | `aparencia/spec.md` | Descartar: já há o tema claro e o escuro |
| 53 | Página de perfil e de grupo personalizada com HTML | `refatoracao-visual/spec.md`, seção 5 | Descartar: o perfil novo cobre quase tudo |
| 24 | App em outros idiomas | `selecao-de-idioma/spec.md` | Descartar: todos falam português |

## Servidor, segurança e instalação

| # | O quê | Onde | Sugestão |
| --- | --- | --- | --- |
| 27 | Alertas de erro e métricas do servidor e do banco. Junta o 39 (Elastic): os logs já saem pelo Loki | `servidor-em-casa/issues/11` e Plano de MVP, Fase 3 | Depois |
| 7 | Instalador assinado, sem o aviso de "Editor desconhecido" | `assinatura-do-instalador/spec.md` | Depois: o certificado é pago |
| 16 | Criptografia das mensagens guardadas (nível A) ou de ponta a ponta (nível B) | Plano de MVP, Fase 7 | Descartar por ora: o servidor é do Nilton |
| 36 | Avaliar um API gateway ou um firewall na frente do servidor | `api-gateway/spec.md` | Descartar: o Cloudflare e os limites do servidor cobrem um grupo de amigos |
| 37 | Deixar o repositório privado | `repo-privado/spec.md` | Descartar: quebra a atualização do app e passa a custar |

## Temas do Nilton, sem spec no repositório

Só os nomes são conhecidos aqui; os textos estão no PC dele.

| # | O quê |
| --- | --- |
| 49 | Instalador personalizado |
| 50 | Latência da voz |
| 51 | Volume dos sons |

## Feito, falta conferir no uso real

Nada a programar, a não ser que o teste ache algum defeito.

| O quê | Versão | O que conferir |
| --- | --- | --- |
| Câmera na chamada (17) | 0.27.1 | Se a taxa de quadros ficou boa |
| Som de mensagem (47) e contador da chamada (44) | 0.28.0 | Uso no Windows |
| Tela em tempo real (43) | 0.29.0 | O atraso entre dois PCs, e um jogo |
| Ausente na chamada (45) e quadro de áudios (20) | 0.32.0 | Dois PCs; o quadro, também com caixa de som |
| Visual novo (28), que incluiu o visual dos canais (29) | 0.32.0 | Todas as telas no Windows |
| Janela de transmitir e som da tela inteira (18) | 0.32.1 | Dois PCs |
| Controle remoto (25), com teclado, só uma janela e a faixa | 0.34.0 | Dois PCs, com dois monitores |
| Música na sala (46) | 0.34.0 | Dois PCs em redes diferentes, com caixa de som |
| Ícone ao lado do relógio (32), perfil (9) e YouTube no painel (46) | 0.35.0, ainda não publicada | Uso no Windows |
| Android: câmera, parar de assistir e volumes (42) | 0.4.1 | Aparelho real |
| Android: perfil (9) | 0.5.0, ainda não publicada | Aparelho real |

## Com data

- **Fim de janeiro de 2027:** passar o DMARC do e-mail (41) para `p=quarantine`, se nenhum e-mail falhar.

## Descartados

- Pelo Nilton, em 23/12/2026: a chamada direta entre duas pessoas, P2P (35).
- Pelo Nilton, em 25/12/2026: a versão web.
- Pelo Nilton, em 26/12/2026: o monitor externo do `/health` (38), o teste de aceite com cinco pessoas (5)
  e o som dos outros apps que abaixa na chamada (40).
- Sem objeto, em 31/12/2026: o `/health` conferindo o LiveKit (14), porque o LiveKit saiu e o monitor foi
  descartado; e o amigo sem áudio (issue 06 de `desktop-ajustes`), que era da voz pelo LiveKit.
