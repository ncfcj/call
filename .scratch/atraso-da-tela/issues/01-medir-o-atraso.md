# Medir o atraso de verdade

Status: ready-for-human
Prioridade: alta
Depende de: Nexus PR 16 no ar

A etapa 1 da [spec](../spec.md). Ela não diminui o atraso: mostra em que etapa ele está, numa
transmissão de verdade.

## O que foi feito

- **Nexus:** um relógio comum aos PCs da sala (`Cliente::relogio`) e o `Carimbo`, com a hora da
  captura e o tempo de cada etapa, dentro do quadro H.264. As versões antigas ignoram o carimbo.
- **Quem transmite:** a hora da captura é a que o Windows dá ao quadro. Com a tela parada, o quadro
  repetido leva a hora de agora. O log ganha `atraso da sua tela:` a cada 30 s.
- **Quem assiste:** `desktop/src/latency.rs` junta as etapas de cada quadro desenhado. O log ganha
  `atraso da tela assistida:` a cada 30 s, e o atraso do último segundo aparece ao lado do nome.
- O laboratório de rede ruim roda no CI do Nexus (`crates/nexus-sfu/tests/atraso.rs`).

## Como ler o log

| Etapa | De | Até |
|---|---|---|
| captura | o Windows compor a imagem | começar a codificar |
| codificação | começar a codificar | sair do codificador, com a fila dele |
| rede | sair do codificador | o primeiro pacote chegar, com o servidor e a fila do roteador |
| espera | o primeiro pacote | o quadro inteiro, com os reenvios |
| decodificação | o quadro inteiro | a imagem pronta, com a fila do decodificador |
| desenho | a imagem pronta | subir para a placa de vídeo |

O monitor leva até mais um quadro para mostrar (16 ms a 60 Hz), e isso fica fora da conta. A câmera
não é medida.

## Falta

- [ ] Repetir a transmissão que deu mais de 1 s, com os dois lados na versão nova, e anotar aqui as
  linhas do log dos dois PCs.
