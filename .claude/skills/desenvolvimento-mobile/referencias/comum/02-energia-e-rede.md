# Energia, rede e dados no celular

Teoria de rede (TCP, UDP, NAT, ICE) está na `fundamentos-de-rede`. Aqui fica o que muda por ser um aparelho a bateria, que anda e que dorme.

## O rádio celular tem cauda

Para mandar um byte, o modem sobe para um estado de alta potência e **fica nele depois de terminar**, esperando mais dados. É a *cauda*.

- Num grande operador dos EUA, o tempo de inatividade antes de baixar era de **11,58 s** no LTE. [estudo: C2]
- Medido em 20 pessoas por cinco meses, o LTE gastou até **23 vezes mais energia** que o Wi-Fi para o mesmo trabalho, e a cauda foi a principal causa. [estudo: C1]
- Tráfego com a tela apagada respondia por **58,5%** da energia de rede; agrupá-lo e soltar o rádio mais cedo poupava até **60,9%** dela. [estudo: C2]

São medidas de 2012, em 4G. Os números de hoje são outros; o mecanismo continua. **Um ping a cada 10 s num app em segundo plano mantém o rádio aceso o tempo todo.**

| Em vez de | Faça |
|---|---|
| perguntar ao servidor de tempos em tempos | push: o sistema mantém **uma** conexão para todos os apps |
| dez pedidos pequenos espalhados | um lote, de preferência quando o rádio já está ligado |
| batimento curto com o app fora da tela | feche a conexão; o push acorda |
| baixar "por via das dúvidas" no celular | adiar para Wi-Fi e carregador, pelo agendador do sistema |

Exceção: **chamada em andamento.** O rádio já está aceso, então o batimento curto que mantém o NAT aberto sai de graça.

## A rede do celular muda, e muito

Trate como normal, não como falha:

1. **Troca de Wi-Fi para celular** muda o IP. TCP e WebSocket morrem sem aviso; UDP preso ao endereço antigo fica mudo. QUIC consegue migrar.
2. **Conectado sem internet**: Wi-Fi de hotel, elevador, sinal de uma barra. "Há rede" não quer dizer "há servidor".
3. **Resposta que se perde.** O servidor fez, o app não soube. Toda escrita precisa de um **identificador gerado no app** para repetir sem duplicar.
4. **Só IPv6 com tradução (NAT64).** Comum em operadoras, e a Apple testa assim. Endereço IPv4 fixo no código quebra; use nome, ou a síntese de endereço do sistema.
5. **CGNAT**: não conte com conexão de entrada.
6. **Dados pagos e modo de economia.** Pergunte ao sistema se a rede é limitada antes de mandar vídeo.

Receita de reconexão:

```
o sistema avisou que a rede mudou? → tente já, sem esperar o tempo limite
falhou?                            → espere 0,5 s, 1 s, 2 s... com sorteio, até um teto (ex.: 30 s)
app foi para o fundo?              → pare de tentar (menos em chamada)
app voltou para a tela?            → zere a espera e tente já
```

Guarde o que a pessoa vê: o conteúdo antigo fica na tela, com um sinal discreto de "sem conexão". Tela em branco com círculo girando é a pior opção.

## Funcionar sem rede

A ordem que dá certo: **a tela lê do banco local; a rede escreve no banco local.** Assim há uma verdade só, a tela abre na hora e a rede vira detalhe. [doc: A25]

| Decisão | Opções | Como escolher |
|---|---|---|
| O que guardar | tudo, ou janela recente | janela recente, com teto em MB e regra para apagar |
| Escrita sem rede | fila persistente, ou recusar | fila para mensagem e reação; recusar para pagamento ou ação que depende do estado atual |
| Conflito | última escrita vence, regra do servidor, CRDT | regra do servidor para quase tudo; CRDT só se duas pessoas editam o mesmo objeto sem rede |
| O que falta buscar | relógio, ou marcador do servidor | marcador (*cursor*) do servidor. **Nunca o relógio do aparelho**: ele erra e o usuário muda |

Fila de envio, o mínimo: identificador do app, ordem por conversa, estado visível (enviando, enviado, falhou), sobreviver ao fechamento do app e botão de tentar de novo.

### Onde guardar

| Dado | Android | iOS |
|---|---|---|
| Lista, mensagem, tudo que se consulta | SQLite (Room, ou o mesmo SQLite no Rust) | SQLite (GRDB, SwiftData, ou no Rust) |
| Preferência simples | DataStore | UserDefaults |
| Token, chave | arquivo cifrado com chave do Keystore | Keychain |
| Imagem que se baixa de novo | pasta de cache (o sistema pode apagar) | pasta `Caches` (idem) |
| Arquivo do usuário | seletor de documentos | seletor de documentos |

Escrita de arquivo que não pode corromper: grave em arquivo novo, `fsync`, renomeie por cima. SQLite: modo WAL, uma transação por lote, nunca na thread da tela.

## Push: como funciona

```
seu servidor ──► FCM (Google) / APNs (Apple) ──► conexão única do sistema ──► app acorda por segundos
```

- **É melhor esforço.** Pode atrasar, juntar ou perder. Push avisa que **há novidade**; a verdade vem do servidor. O APNs guarda **uma** notificação por app quando o
  aparelho está fora do ar. [doc: I40]
- **Dê validade.** Aviso de ligação que chega 5 minutos depois é pior que nada.
- **Urgente é só o que a pessoa vê agora.** Prioridade alta sem aviso visível é rebaixada no Android. [doc: A14]
- **Token muda e morre.** Regrave a cada abertura; apague quando o serviço disser que não existe; apague ao sair da conta.
- **Privacidade:** o conteúdo passa pelo Google ou pela Apple. Mande identificadores e busque o texto, ou cifre o conteúdo e abra no aparelho.
- **Chave do push é segredo de servidor.** Nunca no app nem no repositório.
- Dois aparelhos: ler num deve apagar o aviso no outro.

## Economia, na prática

- Agrupe trabalho adiável e deixe o agendador escolher a hora (WorkManager, `BGTaskScheduler`).
- Pare sensores, animações, câmera e temporizadores ao sair da tela. Confira também o caminho do erro.
- Localização: a menor precisão e a menor frequência que resolvem.
- Tela apagada em chamada: pare todo vídeo, inclusive o recebido.
- Meça com o aparelho **fora do cabo**: carregando, tudo parece bom.
