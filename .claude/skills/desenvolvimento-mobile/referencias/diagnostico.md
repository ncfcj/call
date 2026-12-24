# Diagnóstico: do sintoma à causa

Regra: **reproduza, isole, meça, e só então mude uma coisa por vez**. Pergunte sempre: que aparelho, que versão do sistema, que versão do app, em que rede, app à vista ou não.

## Sintomas

| Sintoma | Primeiras suspeitas | Android: veja | iOS: veja |
|---|---|---|---|
| **App fechou sozinho** | queda, falta de memória, travou, sistema recolheu | `adb logcat -b crash`; `dumpsys activity exit-info <pacote>` | relatórios em Ajustes, Privacidade, Análise; `JetsamEvent`, `0x8badf00d` |
| **Voltou para o começo** | processo morto no fundo, sem estado salvo | `adb shell am kill` e reabra | encerre pelo Xcode com o app no fundo |
| **Push não chega** | permissão, token velho, prioridade rebaixada, forçaram parada, economia do fabricante | `getPriority()`; `dumpsys notification` | ambiente de teste trocado com produção; tópico errado; resposta do APNs |
| **Push atrasa** | prioridade normal em Doze | `dumpsys deviceidle` | prioridade 5, push de fundo |
| **Chamada não toca** | tela cheia negada, canal mudo, Foco | `canUseFullScreenIntent()` | não informou ao sistema a tempo: entrega cortada |
| **Voz some com a tela apagada** | serviço ausente ou do tipo errado; Android 17 cala | `dumpsys activity services <pacote>` | sessão desativada, modo de fundo ausente |
| **Voz some ao tirar o fone** | fluxo desconectado e não reaberto | callback de erro do AAudio | troca de rota |
| **Eco** | dois canceladores, ou nenhum | uso e entrada de comunicação | falta Voice-Processing I/O |
| **Som pipocando** | callback estourando: alocação, trava, log | `getXRunCount()` | Instruments, *Audio System Trace* |
| **Lista engasga** | trabalho na principal, sem chave, imagem grande | Perfetto | *Hitches* |
| **Vídeo congela e volta** | perda sem quadro-chave; sessão de codec inválida ao voltar | erro do `MediaCodec` | `kVTInvalidSessionErr` |
| **Vídeo piora depois de 10 min** | calor | `dumpsys thermalservice` | `thermalState` |
| **Aparelho quente, bateria caindo** | GPS, rádio acordando em pedacinhos, decodificar com tela apagada | `dumpsys batterystats`, Power Profiler | Power Profiler |
| **Funciona no Wi-Fi, falha no 4G** | IPv6 e NAT64, MTU, NAT da operadora | `fundamentos-de-rede` | idem |
| **Falha só no Wi-Fi de casa** | rede local bloqueada pela permissão; roteador sem volta interna | alvo 37 sem `ACCESS_LOCAL_NETWORK` | permissão de rede local |
| **Só acontece em produção** | R8 cortou classe; otimização; assinatura | teste a versão `release` | versão Release, *entitlement* |
| **Só num fabricante** | gestão de bateria, câmera, codec | outro aparelho e Pixel | não se aplica |
| **Instalar falha** | assinatura diferente, versão menor, desenvolvedor não verificado, bloqueador | `adb install` mostra o motivo | perfil vencido ou aparelho não cadastrado |

## A pergunta que mais ajuda

**"O que mudou?"** Versão do app, do sistema, do Xcode, de uma biblioteca, do servidor. Volte uma por vez.

## Coletar bem

```bash
# Android
adb bugreport saida.zip                       # tudo, para analisar depois
adb logcat --pid=$(adb shell pidof -s <pacote>)
adb shell dumpsys meminfo <pacote>
adb shell dumpsys gfxinfo <pacote> framestats
adb shell dumpsys media.audio_flinger          # fluxos de áudio abertos e modo de cada um
adb shell dumpsys activity exit-info <pacote>  # por que morreu
```

```bash
# iOS, num Mac
xcrun devicectl list devices
xcrun devicectl device process launch --console --device <id> <pacote>
log collect --device --last 10m               # registros do aparelho
```

**Cuidado:** relatório completo traz dados pessoais. Peça com licença, guarde pouco, e nunca anexe num repositório público.

## O que o app deve registrar sozinho

- Versão do app e do sistema, modelo, memória total, faixa de uso, economia ligada.
- Ida ao fundo e volta, com horário; troca de rede; motivo da última morte.
- Áudio: taxa, bloco, falhas, trocas de rota. Vídeo: codec escolhido, hardware ou não, tamanho, quadros perdidos.
- Estado térmico quando muda.
- **Nunca**: conteúdo de mensagem, token, endereço completo de pessoa.
