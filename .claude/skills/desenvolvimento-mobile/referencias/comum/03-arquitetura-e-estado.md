# Arquitetura e estado de um app

Camadas, dependências e contratos em geral: `engenharia-de-software` e `arquitetura-de-software`. Aqui, o que é próprio de um app de celular.

## O que torna um app diferente

1. **O sistema é o dono do processo.** Ele cria, pausa, congela e mata. O app não tem `main` que dure.
2. **A tela é descartável.** Girar, dividir a janela ou mudar o idioma pode recriá-la.
3. **Há uma thread sagrada.** Só a principal mexe na tela, e se ela para o app congela.
4. **Versões antigas vivem anos.** Não dá para obrigar todos a atualizar no mesmo dia; o servidor convive com app velho.

## O desenho que os dois fabricantes recomendam

```
┌──────────── tela (Compose / SwiftUI) ───────────┐   função do estado: não guarda verdade
│   estado ▲                       │ evento       │
├──────────┴───── guardião do estado ▼────────────┤   ViewModel / @Observable; ou o núcleo em Rust
│   retrato pronto para mostrar; regras da tela   │
├─────────────────────────────────────────────────┤
│   dados: uma verdade por assunto (repositório)  │   banco local + rede + push
└─────────────────────────────────────────────────┘
```

- **Tela = função do estado.** Compose e SwiftUI redesenham quando o estado muda. Não chame a tela para "atualizar": mude o estado.
- **Fluxo de mão única:** estado desce, evento sobe. [doc: A25] Quando algo aparece errado, há um lugar só para olhar.
- **Uma verdade por assunto.** Se a lista e o detalhe têm cada um a sua cópia da mensagem, um dia vão discordar.
- **Estado impossível não se representa.** Em vez de `carregando`, `erro` e `dados` soltos, um tipo com casos: `Carregando | Pronto(dados) | Falhou(motivo, dados antigos)`.
- **Evento de uma vez só** (aviso rápido, navegar) não é estado: entregue por fila, com destino certo, ou ele se repete ao girar a tela.

### Onde cada estado mora

| Estado | Vive em | Sobrevive a girar | Sobrevive ao processo morrer |
|---|---|---|---|
| Animação, foco, item pressionado | a própria tela | não precisa | não |
| Texto digitado, posição da lista, aba | estado salvo da tela | sim | **sim** (poucos KB) |
| Dados da tela | guardião do estado | sim | recarrega do banco |
| Mensagens, conta | banco local | sim | sim |
| Chamada em andamento | serviço do processo, **nunca a tela** | sim | não: a chamada cai junto |

O teste que pega quase todo mundo: digite algo, ponha o app no fundo, **mate o processo** e volte. Como fazer está em [07-testes-e-entrega.md](07-testes-e-entrega.md).

## Concorrência

- Na thread principal: só desenhar e trocar estado. Disco, rede, JSON grande, imagem, criptografia e Keystore ficam fora.
- **Quem cria a tarefa é dono dela.** Tarefa de tela morre com a tela; envio de mensagem não pode morrer com a tela e pertence ao app.
- Cancelar é parte do contrato: buscar "ab" tem de cancelar a busca de "a", ou a resposta velha chega por último e vence.
- Muitos avisos por segundo ("mudou, mudou, mudou"): junte e redesenhe no máximo uma vez por quadro.
- Regras do Rust (threads, async, travas): `rust-performatico`.

## Núcleo compartilhado e casca nativa

Quando dois apps repetem regra, protocolo ou mídia, o núcleo comum paga. Regras de uma ponte saudável:

1. **A ponte leva retratos e ações, não objetos vivos.** O núcleo diz "mudou"; a casca pede o retrato e desenha.
2. **Dado em massa não atravessa.** Vídeo vai do decodificador à superfície; áudio fica no callback nativo.
3. **Nada de chamada bloqueante na thread da tela.** Ler um retrato pode custar; meça com a conversa grande, não com três mensagens.
4. **Erro atravessa como tipo**, com texto pronto ou código. Pânico do lado de lá derruba o app: trate como defeito.
5. **O núcleo não conhece o sistema.** O que é da plataforma (cofre, relógio, rede disponível, permissão) entra por interface que a casca implementa. É isso que
   permite testar no PC.
6. **O ciclo de vida atravessa explicitamente**: "fui para a frente", "fui para o fundo", "a rede mudou".

O app Android do Call já segue esse desenho ([call.md](../call.md)). A escolha entre núcleo comum e outras tecnologias está em [06-tecnologia.md](06-tecnologia.md).

## Navegação

- O voltar pertence ao sistema: gesto no Android, borda no iOS. Ele fecha o que está por cima e nunca apaga trabalho nem desliga chamada.
- Toda tela importante tem um **endereço** (link profundo). Notificação, link e busca chegam pelo mesmo caminho.
- Ao abrir por notificação, monte a pilha: voltar leva à lista, não para fora do app.
- Passe **identificadores** entre telas, não objetos: o objeto envelhece e não cabe no estado salvo.

## Conversar com o servidor

- Todo campo novo é opcional e tem padrão; campo desconhecido é ignorado; valor de enum desconhecido não derruba.
- Mande a versão do app em cada pedido. Tenha desde o primeiro dia a resposta "esta versão não serve mais", com o botão de atualizar.
- Liga e desliga remoto para o que é arriscado: consertar pela loja leva dias.
- Não remova rota enquanto houver versão que a usa. Olhe o número, não a data.

## Quanto separar em módulos

Comece com um módulo de tela e um núcleo. Separe quando a compilação doer, quando duas pessoas brigarem pelo mesmo arquivo ou quando algo precisar ser reusado. Camada
que só repassa chamada é custo sem retorno: a de casos de uso é opcional até para o Google. [doc: A25]
