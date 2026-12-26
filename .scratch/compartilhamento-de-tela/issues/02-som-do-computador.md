# O som do computador junto com a tela inteira

Status: ready-for-human
Prioridade: alta (pedido do dono do produto em 26/12/2026)
Depende de: 01.

O código está pronto. Falta a conferência entre dois PCs, no fim deste arquivo.

## Objetivo

Quem transmite um monitor inteiro pode mandar junto o som do computador: o jogo, o vídeo, a música.
Quem assiste ouve, com o volume da transmissão, que já é separado do volume da voz. Até aqui só a
transmissão de uma **janela** levava som.

## Regras

1. **O som é o do computador inteiro, menos o do Call.** Nem a voz dos outros, nem os toques, nem o
   quadro de áudios, nem a tela que a pessoa esteja assistindo voltam para a chamada.
2. **Vale para qualquer monitor.** O Windows não separa o som por monitor: com dois monitores, vai o
   som de todos os programas, inclusive os que estão no outro.
3. **Só vai se a caixa estiver marcada.** Na aba Telas ela diz "Compartilhar também o som do
   computador"; na aba Janelas, "Compartilhar também o som da janela". É a mesma escolha nas duas.
4. **Trocar a qualidade ou a fonte mantém a escolha**, como já era nas janelas.
5. **Só desce para quem assiste**, como o som da janela.
6. **Se o som falhar, a imagem continua.** O motivo vai para o `log.txt`, nas linhas `tela:`.

## Como

- `desktop/src/loopback.rs` já captura o som de um processo pelo loopback de processo do WASAPI, com
  `PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE`. A tela inteira usa a mesma captura com o modo
  `EXCLUDE_TARGET_PROCESS_TREE` e o processo do próprio Call. O Chromium tem um modo com o mesmo
  desenho: tudo menos o som dele.
- O resto do caminho é o do som da janela: Opus estéreo a 128 kbps, publicado como `SomDaTela`. O Nexus
  e o servidor não mudam, e um app antigo já ouve o som da tela inteira de um app novo.

## Limites conhecidos

- **Windows 10 2004 ou mais novo.** Antes disso a imagem vai sem som.
- **Tudo o que toca vai junto**, inclusive notificações e a chamada de outro programa.
- **O som das reuniões do Teams pode não ir.** Há relato, sem resposta da Microsoft, de que esse
  loopback o pega em silêncio.
- **Sem fone, o som pode chegar duas vezes:** pela transmissão e pelo microfone, que ouve a caixa de
  som. O cancelamento de eco só conhece o que o Call toca. Já é assim com o som da janela.

## Fora do escopo

- Escolher quais programas entram no som.
- Cancelar no microfone o som dos outros programas.
- O redesenho da janela de escolher a tela, que tem trabalho próprio.

## Como conferir

- Automático, num Windows com saída de som:
  `cargo test -p call-desktop loopback -- --ignored`. Toca um tom baixo e confirma que ele entra na
  captura de todos os programas e some quando o Call é o excluído.
- `scripts/teste-compartilhamento-de-tela.ps1`, passo 4b.
- **Entre dois PCs:** quem transmite, de fone, marca a caixa, escolhe a tela inteira e toca um vídeo.
  Quem assiste ouve o vídeo, fala, e não ouve a própria voz de volta.

## Comments

- 05/12: o som **de uma janela** entrou na issue 01, a pedido. Faltava o do computador inteiro.
- 26/12: pedido o som na tela inteira, com especificação e desenvolvimento juntos.
