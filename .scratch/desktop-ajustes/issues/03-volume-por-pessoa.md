# Volume de cada pessoa na chamada de voz, de 0% a 200%

Status: ready-for-human

## O problema

Numa chamada, não dá para ajustar o volume de uma pessoa só: quem fala baixo (ou alto demais)
fica assim para todos. Hoje só existe o "Sem som", que corta todo mundo.

## O que fazer

- Na lista do canal de voz (`desktop/src/chat.rs`, `voice_rows`), cada pessoa da chamada ganha
  um controle de volume, de 0% (sem som) a 200%, com 100% como padrão.
- O ajuste vale só para quem ajustou (é local, não muda o que os outros ouvem).
- Caminho provável: o volume da faixa remota no SDK do LiveKit (`RemoteAudioTrack`; conferir se a
  0.12 expõe volume/ganho no `rtc` ou se é preciso aplicar o ganho num `AudioStream` próprio).
  Acima de 100% precisa de ganho de verdade, com limite para não distorcer.
- Guardar o volume por usuário (id), para valer na próxima chamada.
- A web está congelada: só o desktop.

## Como conferir

Numa chamada com duas pessoas, pôr uma em 0%: para de ouvir só ela. Em 200%: fica mais alta que
as outras. Sair e entrar de novo: o volume continua.

## Comments

- Triagem: o SDK 0.12.1 (o mais novo) não expõe o volume de uma faixa remota. O libwebrtc dentro
  dele tem (`AudioSourceInterface::SetVolume`, de 0 a 10). Decidido com o usuário: patch local
  do `webrtc-sys` e do `libwebrtc` em `vendor/` (veja `vendor/README.md`), em vez de tocar o
  áudio por conta própria, que arriscava eco.
- O botão direito no nome de outra pessoa na lista da chamada abre um menu no cursor, como o do
  Discord, com o volume de 0% a 200%, de 5 em 5. Clicar fora fecha.
  O ganho é aplicado a cada releitura da sala, então vale também para quem entra depois, e o
  WebRTC o reaplica quando o deaf solta a faixa. Grava em `volume.<id>=<%>` no `config.txt` ao
  soltar o controle.
- Feita no PR da issue 03 (v0.1.3). Falta o teste manual: `scripts\teste-desktop-volume.ps1`.
