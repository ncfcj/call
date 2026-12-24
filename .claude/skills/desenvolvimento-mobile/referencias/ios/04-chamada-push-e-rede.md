# iOS: chamada, push e rede

Codec, eco e qualidade: `transmissao-multimidia`. ICE e NAT: `fundamentos-de-rede`.

## Push (APNs)

| Tipo | Prioridade | Tamanho | Para |
|---|---|---|---|
| `alert` | 10 (já) ou 5 | 4 KB | mensagem, menção |
| `background` | **5, obrigatório** | 4 KB | sincronizar, sem promessa |
| `voip` | 10 | **5 KB** | chamada chegando, só isso |
| `liveactivity` | 5 ou 10 | 4 KB | atualizar a Live Activity |

[doc: I40, tipo `liveactivity` e uso da 10 em `voip`: prática] Pontos que mordem:

- Chave `.p8` (token) no servidor, não certificado que vence. Ambiente de teste e de produção têm **endereços diferentes**: token de um não serve no outro.
- Aparelho desligado: o APNs guarda **uma** notificação por app. Não conte com a fila; sincronize ao abrir.
- `apns-collapse-id` substitui em vez de empilhar; `thread-id` agrupa por conversa.
- Extensão de aviso (`mutable-content: 1`) baixa a imagem ou decifra o texto antes de mostrar. Estourou o tempo, sai o original: mande um texto original aceitável.
- *Communication Notifications* mostra a foto de quem mandou e respeita o Foco.
- `410` na resposta: apague o token.

## Receber uma chamada

```
push voip ──► pushRegistry(didReceiveIncomingPush)
                  │ informe a chamada ANTES de devolver o controle
                  ▼
     LiveCommunicationKit (ou CallKit) ──► o sistema mostra e toca
                  │ a pessoa atende
                  ▼
     conecte a mídia ──► cumpra a ação de atender ──► o sistema ativa o áudio ──► comece o som
```

1. **Todo push `voip` tem de virar chamada no sistema**, ou o app é encerrado, e repetir faz o iOS parar de entregar. [doc: I5, I8] No iOS 26.4 em diante, `mustReport` vem falso quando o app
   está à vista ou já em chamada. [doc: I6]
2. `apns-expiration` zero ou poucos segundos: chamada velha não pode tocar. [doc: I5]
3. **Não cancele por push**: a outra ponta avisa pela conexão que o app abriu ao acordar. [doc: I5]
4. Já desistiu quando o push chegou? Informe a chamada e **encerre em seguida**. Continua obrigatório.
5. Cumpra a ação de atender **depois** de conectar; o sistema mostra "conectando" até lá.
6. Token do PushKit é **outro**, diferente do token de avisos. Guarde os dois.

### LiveCommunicationKit ou CallKit

A Apple hoje aponta o **LiveCommunicationKit** (iOS 17.4 ou mais novo) como o caminho moderno, e aconselha quem usa `CXProvider` a migrar. [doc: I7, I8] Para app novo, comece por ele. CallKit
continua funcionando e tem dez anos de exemplos, o que vale quando algo der errado.

Para **sala de voz** em que a pessoa entra por vontade própria, a integração também compensa: tela bloqueada, botão do fone, carro e a convivência com a ligação da operadora.

Na China continental, CallKit é barrado pela loja: desligue por região se for publicar lá. [prática]

## Manter a chamada viva

- Modos `audio` e `voip`, com o áudio de verdade ativo.
- Ligação da operadora chegou: a sua vai para espera. Pare de mandar som, mantenha a conexão.
- Vídeo com o app no fundo: a câmera **para**, salvo com a janela flutuante e o acesso a câmera em multitarefa. Avise o outro lado, em vez de congelar o quadro.
- Janela flutuante de chamada: `AVPictureInPictureVideoCallViewController`.
- Perto do rosto: `isProximityMonitoringEnabled`. Vídeo na tela: `isIdleTimerDisabled`, e desligue ao sair.
- Fone Bluetooth com microfone usa o perfil de chamada, com menos qualidade.

## Rede

- `NWPathMonitor` avisa de troca e diz se é cara (`isExpensive`) ou com dados reduzidos (`isConstrained`). Respeite o **Modo de Poucos Dados**.
- Não teste antes de conectar: tente, e use `waitsForConnectivity`.
- `URLSessionWebSocketTask` ou `Network.framework`; socket direto do Rust também funciona, com um preço: não acorda o rádio sozinho em alguns casos. [prática]
- HTTPS é obrigatório (*App Transport Security*). Exceção pede justificativa na revisão.
- **Só IPv6**: a revisão testa em rede com NAT64. Endereço IPv4 escrito no código falha; use nome.
- Encerrou por ir ao fundo: sockets podem voltar mortos. Reabra sempre.

### Rede local

Pede permissão **sair** para um IP da rede local, em TCP ou UDP, assim como mandar para o grupo. Receber direto não pede. [doc: I16]

- Texto em `NSLocalNetworkUsageDescription`; serviços em `NSBonjourServices`. Multicast próprio exige *entitlement* pedido à Apple.
- **Não há como consultar** se foi concedida. Trate falha como possível recusa.
- Se ainda não perguntou e o app está no fundo, a negação é **calada**. Provoque a pergunta com o app à vista.
- O simulador **não testa isto**.
- Vale para candidatos locais do ICE e para servidor na mesma casa. Em Rust com UDP cru, conectar o socket ao destino provoca a pergunta.
