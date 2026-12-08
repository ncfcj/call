# Microfones e saídas somem da lista na aba Áudio

Status: ready-for-human

## O problema

Depois da 0.21.1, faltavam dispositivos na aba Áudio: um microfone não aparecia e, no PC de um
amigo, o fone não aparecia nem em Microfone nem em Saída. Ficava só o "Padrão do sistema".

O módulo de áudio novo do Windows (issue 11) lista os nomes com duas entradas extras no começo
("Default - " e "Communication - "), mas a contagem (`RecordingDevices`, `PlayoutDevices`) vem só
com os dispositivos de verdade. O `AdmProxy` descontava as duas entradas também da contagem: com
N dispositivos, a lista mostrava N-2, e os dois últimos sumiam. Com um ou dois dispositivos,
não sobrava nenhum.

## O que fazer

No `AdmProxy` (`vendor/webrtc-sys/src/adm_proxy.cpp`), a contagem volta a ser a do módulo, sem
desconto; o índice dos nomes e da escolha continua deslocado em 2. O
`vendor/saida-de-audio-do-windows.patch` é regerado.

## Teste

`scripts\teste-desktop-dispositivo.ps1`, passo 0: a aba Áudio mostra os mesmos microfones e saídas do
Windows, e a escolha de um deles funciona na chamada.
