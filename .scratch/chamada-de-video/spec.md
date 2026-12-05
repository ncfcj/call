# Chamadas de vídeo, privadas e em servidores

Status: needs-triage
Prioridade: baixa (17) — trabalho grande; destrava o compartilhamento de tela
Depende de: nada para o vídeo nos canais de voz de servidor; `chamada-privada` para o vídeo na
chamada privada
Bloqueia: nada. A publicação e a exibição de vídeo já existem no `desktop/src/screen.rs`
(compartilhamento-de-tela 01): a câmera reusa as duas.

## Objetivo

Ligar a câmera numa chamada de voz (de servidor ou privada) e ver a câmera de quem estiver com ela
ligada.

## Escopo inicial

- Botão de câmera ao lado do mudo; escolha da câmera nas configurações de áudio e vídeo.
- Grade com as câmeras ligadas; clicar num vídeo o amplia.
- A câmera escolhida fica guardada no `config.txt`, como o microfone.

## Pontos de atenção

- **Captura da câmera.** O SDK Rust do LiveKit publica vídeo a partir de quadros que nós entregamos
  (`NativeVideoSource`), mas não abre a câmera. Precisamos de uma captura própria (Media Foundation
  no Windows, ou um crate como o `nokhwa`) e converter para o formato que o SDK aceita.
- **Exibir vídeo no iced.** Mandar cada quadro como uma imagem nova (`image::Handle`) gasta CPU e
  memória. Provavelmente precisa de um widget com textura própria no `wgpu`. É o maior risco para a
  meta de consumo da 4e.
- **Codificação.** Sem codificador por hardware, o vídeo pesa na CPU. Verificar o que o libwebrtc
  do SDK oferece no Windows (NVENC, AMD, Intel) e começar com resolução e taxa baixas (360p, 15 a
  30 fps) e simulcast.
- **Banda e custo.** Vídeo gasta muito mais banda que voz no LiveKit Cloud. Medir antes de liberar
  para servidores com muita gente, e pensar num limite de câmeras por sala.
- **Privacidade.** A câmera nunca liga sozinha ao entrar numa chamada; indicador claro de câmera
  ligada.
- **Web congelada.** Quem está na web não vê o vídeo, e decidir se ela mostra pelo menos um aviso.
  A voz da web não pode quebrar com um vídeo na sala.

## Possíveis impossibilidades

Nenhuma de princípio. O consumo baixo da 4e com várias câmeras pode não ser alcançável: a meta de
memória e CPU numa chamada com vídeo precisa ser redefinida nesta spec.

## Muda o que já existe

A medição da 4e ganha um cenário com vídeo e metas próprias. Os cenários sem vídeo continuam com
as metas atuais.

## Plano de testes

Automatizados:

- `core`: estado da grade (quem tem câmera, qual está ampliado) e a escolha de câmera guardada
  sobrevivendo a ida e volta pelo `config.txt` (como `settings_survive_a_round_trip`).
- Conversão de quadros da câmera para o formato do SDK, com quadros fixos de teste.

Funcional (`scripts/teste-chamada-de-video.ps1`): ligar e desligar a câmera num canal de voz e numa
chamada privada; ver a câmera da outra pessoa; trocar de câmera com a chamada aberta; tirar a
câmera USB no meio da chamada sem o app travar; uma pessoa na web na mesma sala continua falando
e ouvindo.

Medição: `scripts/medir.ps1` num cenário novo com duas câmeras ligadas, comparado com a chamada só
de voz.

Regressão: a comum, com atenção a `teste-desktop-voz.ps1` (inclusive com a web) e à medição da 4e
sem vídeo, que não pode piorar.
