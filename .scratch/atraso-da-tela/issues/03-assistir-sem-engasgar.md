# Assistir sem engasgar

Status: ready-for-human
Depende de: [02](02-seguir-a-banda.md), Nexus PR 19 no ar

Vem do teste de 22/12 (16h12 às 16h17), em que a tela chegou "praticamente um slideshow". Adianta uma
parte da etapa 5 da [spec](../spec.md).

## O que se sabe

- **Quem transmitia estava bem:** 60 fps em 4K, captura e codificação somando de 8 a 11 ms.
- O executável do teste não tinha a etapa 2, e o servidor já tinha. No laboratório, essa combinação com
  4K60 (25 Mbps) numa internet de 15 Mbps dá 7 fps. Com a etapa 2, 58 a 60 fps, a ~20 ms.
- Falta o `log.txt` do PC que assistia para dizer se foi a internet ou o processador dele.

## O que mudou

- **Decodificador da placa de vídeo**, com o OpenH264 de reserva. `CALL_DECODIFICADOR=software` deixa só
  o OpenH264. O log diz qual está em uso: `vídeo novo: decodificador por ...`.
- **Quadros que chegam juntos não recomeçam mais a imagem.** Quatro de uma vez já faziam o app esperar um
  quadro-chave, que é grande e segura outros atrás dele. Agora ele pula os quadros de que nenhum outro
  depende, e só recomeça com 250 ms de atraso.
- **Uma pausa do Wi-Fi não derruba mais a taxa** (Nexus): 150 ms parados a levavam de 25 para 1 Mbps.

## Falta

- [ ] Repetir o teste com os dois PCs no executável novo e ler o log dos dois.
- [ ] Conferir a decodificação pela placa num PC de verdade (`examples/medir.rs` do Nexus, com 1 no fim).
- [ ] A imagem ainda desce da placa para a memória e volta para o desenho.
