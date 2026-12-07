# Transmissão limitada à resolução da fonte e nomes cortados no diálogo

Status: ready-for-agent
Prioridade: média
Depende de: `compartilhamento-de-tela` 01 (v0.18.0)

As partes 1 e 3 da spec: os dois ajustes do lado de quem compartilha. Versão PATCH.

## O que fazer

- **Teto na fonte.** A thread da captura mede o primeiro quadro antes de publicar. A resolução
  publicada é `fit(fonte, qualidade)`: nunca maior que a fonte, na proporção dela e par. O
  `NativeVideoSource` e o bitrate (0,05 bit por pixel por quadro) usam essa resolução. Sem quadro
  em meio segundo (janela minimizada), fica a resolução da qualidade, como antes.
- A qualidade guardada é a mais baixa que dá o mesmo resultado: "4K 60fps" numa tela 2560x1440
  vira "2K 60fps".
- **Diálogo de qualidade** (a transmissão no ar): as qualidades acima da fonte ficam desligadas,
  com a dica "A fonte é 2560x1440". No diálogo de compartilhar a fonte ainda não foi escolhida:
  a lista continua inteira, e o teto vale ao começar.
- **Log:** `tela: fonte 2560x1440, compartilhando em 2560x1440 (2K 60fps)`.
- **Nomes:** no diálogo de compartilhar, o título da tela ou janela corta com "..." na largura
  do cartão (o `one_line` da lista de amigos), com o título inteiro na dica do mouse.
- Fica para a 02: o HUD de quem assiste mostrando a resolução.

## Como conferir

- Unidade: a resolução publicada e a qualidade guardada para 4K, 1440p, 1080p, ultrawide
  (3440x1440) e janela 800x600; o bitrate segue a resolução publicada.
- Funcional: `scripts\teste-tela-fonte.ps1`.
