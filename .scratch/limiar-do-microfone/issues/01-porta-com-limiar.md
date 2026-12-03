# Porta do microfone com limiar e soltura, e o estimador automático

Status: ready-for-human
Prioridade: alta (3)
Depende de: nada. Spec: `.scratch/limiar-do-microfone/spec.md`

## O que fazer

- **Vendor:** na `GatedTransport` do `porta-do-microfone.patch`, o nível RMS do quadro em dBFS
  num atômico, o limiar e a soltura (300 ms) em atômicos, e a condição
  `porta aberta E (limiar desligado OU nível acima do limiar OU ainda na soltura)`. As funções
  reexportadas no `libwebrtc` como o `set_capture_gated`. Num `.patch` novo, citado no
  `vendor/README.md`.
- **Core:** o `InputMode` (`Voice { auto, threshold_db }` e `PushToTalk`) e o estimador do
  limiar automático (10º percentil de ~5 s de nível, mais 12 dB, entre -70 e -20 dB), puro.
- **Desktop:** o limiar salvo nas configurações chega à porta ao entrar na chamada e quando muda.
  Sem tela ainda: o padrão é o de hoje (limiar desligado).

## Como conferir

- Testes de unidade do estimador e do `InputMode` no `settings`, incluindo a configuração antiga
  só com a tecla de PTT.
- Teste do cálculo do nível em dBFS.
- Os scripts de chiado e de PTT continuam passando.

## Comments

- Feita no branch `limiar-01` (v0.10.0). O vendor ganhou o `limiar-do-microfone.patch`, citado no
  `vendor/README.md`: nível RMS em dBFS de cada quadro, limiar e 300 ms de soltura. O
  `capture_level_db` já está exportado para o medidor das issues 02 e 03.
- No core, `InputMode` (guardado como `voz,auto,-45`, `voz,manual,-40` ou `ptt`) e
  `AutoThreshold`, com testes. O laço que alimenta o `AutoThreshold` fica para a issue 02.
- No desktop, a chave `input_mode` do `config.txt`. Sem ela, quem tinha tecla de PTT fica no
  `PushToTalk` e os outros com o limiar desligado, como hoje. O limiar vai para a porta ao abrir
  o app; o atômico é global, então vale para toda chamada. Ainda não há tela para mudá-lo.
- O cálculo do nível em dBFS é C++ no vendor, sem teste de unidade (o vendor fica fora dos testes
  do workspace). Quem confere é o `scripts\teste-desktop-limiar.ps1`, que põe a linha no
  `config.txt`, pede para conferir que teclado não passa e fala passa, e devolve o arquivo.
- No primeiro teste do usuário, só com a linha no `config.txt` (-40 dB), o teclado e a respiração
  ainda passavam; a fala passava inteira. Sem medidor não dava para saber se o teclado chegava
  acima de -40 dB (o nível é medido antes do ganho automático) ou se o limiar não chegava à
  porta. A tela da issue 02 entrou no mesmo PR, com o medidor, e o app passou a registrar
  `voz: modo de entrada ...` no `log.txt` ao abrir e a cada mudança.
