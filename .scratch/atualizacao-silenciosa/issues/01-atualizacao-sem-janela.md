# Atualização sem a janela do instalador, baixada antes e instalada ao fechar

Status: ready-for-human
Prioridade: média (8)
Depende de: nada

## O que fazer

Tudo o que a spec pede, numa issue só (decisão da triagem):

- O instalador roda em silêncio (`/S /R`): nenhuma janela, e o Call reabre sozinho.
- Achada a versão nova, o app baixa e confere a assinatura em segundo plano, com o progresso.
- Na abertura, fora de chamada, instala direto, com o progresso na tela do app.
- Com o app em uso, a faixa diz "Versão X pronta" e o botão "Reiniciar para atualizar". Na
  chamada, o botão espera a chamada acabar.
- Ao fechar o app com o download pronto, instala sem perguntar e sem reabrir (`/S` só).
- Antes de instalar, grava `updating=<versão>` no `config.txt`. Na abertura seguinte, com a
  versão ainda antiga, avisa "A atualização para X não terminou", com "Tentar de novo",
  "Instalar manualmente" (o modo com janela de hoje) e "Continuar sem atualizar". (Depois:
  o "Instalar manualmente" saiu; ver os Comments.)

## Como conferir

- Testes de unidade do `updating=` e da decisão da abertura.
- `scripts/teste-desktop-atualizacao-silenciosa.ps1`.

## Comments

- 02/12/2026: implementada no branch `atualizacao-01` (v0.11.0). O modo do instalador é escolhido
  na hora de instalar: `Quiet` (`/S /R`) na abertura e no botão, `Passive` no "Instalar
  manualmente" e, ao fechar, só `/S` (o modo `BasicUi` não passa argumento ao NSIS), para não
  reabrir o app. Na chamada, nada instala a não ser ao fechar. O teste usa o instalador do último
  release, servido como 9.9.9, e confere pelo `DisplayVersion` do registro do Windows se o
  instalador rodou até o fim.
- 02/12/2026: ajustes da revisão da tela. O "Instalar manualmente" saiu, junto com o modo
  `Passive`. "Continuar sem atualizar" virou um botão secundário, ao lado do "Tentar de novo",
  os dois à direita, e o texto dos botões não quebra mais. O cenário 4 do script saiu.
