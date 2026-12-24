# 6. Resiliência, operação e segurança

Sumário: [timeout](#timeout) · [retry](#retry) · [sobrecarga](#sobrecarga) · [metaestável](#falha-metaestável) ·
[isolar](#isolar-o-estrago) · [saúde](#verificação-de-saúde) · [SLO](#slo-e-orçamento-de-erro) ·
[observar](#observabilidade) · [deploy](#deploy) · [desastre](#desastre-rpo-e-rto) · [segurança](#segurança-é-arquitetura)

Objetivo: falha pequena continua pequena, é percebida e passa sozinha ou com um passo conhecido.

## Timeout

- **Toda chamada para fora do processo tem prazo.** O padrão de muita biblioteca é infinito.
- Escolha pelo percentil do outro lado: aceito 0,1% de desistência à toa? Use o p99,9 dele, com folga.
  [relato: AWS] Vale entre serviços próximos. Para o app do usuário, a rede manda: meça no cliente, some a pior
  ida e volta aceitável e separe o prazo de conectar do prazo de responder.
- **Propague o que resta.** Quem tinha 2 s e gastou 0,5 s repassa 1,5 s. Trabalho para quem já desistiu é
  carga sem vazão útil.
- Prazo muito longo também derruba: poucas chamadas penduradas esgotam threads e conexões.

## Retry

Repita só se: o erro é **passageiro**, a operação é **idempotente** e há **orçamento**.

- Espera exponencial com teto **e sorteio**. Sem sorteio, todos voltam juntos. Prefira o sorteio cheio,
  `aleatório(0, min(teto, base × 2ⁿ))`: espalha mais que somar uma pequena fração à espera.
  [relato: AWS, *Exponential Backoff and Jitter*; referência]
- **Repita em uma camada só.** Cinco camadas com três tentativas cada multiplicam a carga do banco por
  **243**. [relato: AWS]
- Orçamento: repetições até ~10% dos pedidos do cliente, e no máximo três tentativas por pedido.
  [relato: Google SRE]
- Respeite `Retry-After`. "Estou sobrecarregado" e "pedido inválido" precisam ser erros distintos.
- **Disjuntor** (*circuit breaker*): para de chamar quem está fora. Ajuda, mas cria dois modos de operação
  difíceis de testar; um balde de fichas para as repetições costuma bastar.

## Sobrecarga

Todo sistema tem um limite. A escolha é entre recusar o excesso ou falhar para todos.

1. **Limite a concorrência** (pedidos em andamento), não só a taxa. Passou, responda 429 ou 503 na hora.
2. **Fila curta:** para carga estável, até metade do número de trabalhadores. [relato: Google SRE] Fila
   longa só transforma erro rápido em erro lento.
3. **Priorize:** verificação de saúde, depois terminar o que começou, depois gente, depois robôs e tarefas.
4. **Degrade:** sem contagem, sem prévia, página menor. Teste o modo degradado: código que nunca roda não
   funciona.
5. **Contrapressão:** cada fila interna é limitada e o cheio tem uma regra escrita: bloquear, descartar o
   velho, descartar o novo ou desligar o lento.

## Falha metaestável

O gatilho passa, e o sistema **continua** caído, porque a própria queda gera a carga que o mantém no chão.
[estudo: Bronson et al., 2021; Huang et al., 2022] Em 21 incidentes públicos, retry sustentava mais da
metade, e a saída usual foi **cortar carga**, não esperar.

Laços a procurar no desenho:

- Lento → cliente repete → mais lento.
- Cache vazio → banco lento → resposta não chega a tempo → cache segue vazio.
- Queda → todos reconectam e baixam tudo → queda.
- Fila cheia → todo item sai atrasado → é descartado e repetido.
- Verificação de saúde estoura sob carga → tira a máquina → as outras recebem mais.

Para cada laço: o que o limita? E **como se corta a carga à mão**, por um botão que já existe e já foi
testado?

## Isolar o estrago

- **Anteparas** (*bulkheads*): pool, fila e limite por tipo de trabalho. Relatório lento não pode ocupar
  a conexão do login.
- **Células:** cópias completas e independentes, cada uma com uma fatia dos usuários; um roteador fino na
  frente. Com 10 células, um deploy ruim atinge 10%. [norma: AWS] Também limita o tamanho máximo que
  precisa ser testado.
- **Estabilidade estática:** na falha, siga com o que já se tem, sem precisar criar nada. Exemplo da AWS:
  com três zonas, rode a 66% para que duas aguentem tudo. Depender de "subir mais uma" na hora do
  desastre é depender do plano de controle no pior momento.
- **Dependência mole ou dura:** para cada uma, pergunte se dá para seguir sem ela. E-mail fora do ar não
  pode impedir o login por senha.

## Verificação de saúde

| Tipo | Responde | Quem usa |
|---|---|---|
| **Viva** | O processo não travou | Quem reinicia |
| **Pronta** | Pode receber tráfego agora | Balanceador, deploy |
| **Profunda** | Banco e parceiros respondem | Painel e alerta |

Não ligue a profunda ao reinício nem à retirada automática: o banco pisca, todas as instâncias "ficam
doentes" juntas e o que era lentidão vira queda total. [relato: AWS]

## SLO e orçamento de erro

- **SLI:** eventos bons ÷ eventos totais, do ponto de vista de quem usa. **SLO:** a meta em uma janela.
  **Orçamento:** 100% − SLO; é o quanto se pode gastar com mudança. [norma: Google SRE]
- Comece com dois ou três, da jornada que importa. Para um app de voz e chat: "entrou na chamada em até
  3 s", "minutos de chamada sem queda", "mensagem entregue em até 1 s".
- Em mídia, meça também a **qualidade**, no cliente: perda, variação do atraso, tempo de imagem congelada e
  atraso da boca ao ouvido. "Conectado" não quer dizer "dá para conversar".
- **100% é a meta errada.** A internet do usuário já falha mais que isso.
- Alerte pela velocidade com que o orçamento queima, não por CPU alta.
- Cada nove a mais custa muito mais que o anterior. Confira se a energia, a internet e a operação de uma
  pessoa **permitem** o número antes de prometê-lo.

## Observabilidade

- **Métricas** dizem que há problema; **logs** e **rastros** dizem qual. Um id de correlação atravessa tudo.
- Quatro sinais: latência (separando sucesso de erro), tráfego, erros e saturação. [norma: Google SRE]
- Rótulo de métrica com id de usuário ou de sala explode o banco de métricas. Isso vai em log.
- Meça **onde o usuário está**: o servidor não vê quem não conseguiu chegar.
- O monitor não pode morrer junto com o monitorado. Tenha um sinal de fora.
- Todo alerta que acorda alguém pede uma ação. O resto é painel.

## Deploy

- Mude pouco por vez. O que mais derruba sistema é mudança: nos incidentes metaestáveis do estudo acima,
  ~45% dos gatilhos foram erro de engenharia (configuração, deploy ou bug latente) e ~35%, pico de carga.
- **Separe publicar de ligar:** código no ar desligado por uma chave.
- **Voltar tem de ser um comando.** Isso exige que o esquema do banco sirva à versão anterior
  **e** que ela aceite subir com migrações que não conhece ([cap. 9](09-evoluir.md)). Ensaie a volta com uma
  migração nova, não só com uma imagem quebrada.
- Etapas: uma máquina ou fatia, observar, o resto. Com uma só instância não há canário; compense com teste
  da imagem exata que vai ao ar e volta automática.
- **Encerrar com educação:** ficar "não pronta", terminar o que começou, fechar as conexões longas aos
  poucos, sair. Em WebSocket, fechar todas no mesmo instante cria a manada.

## Desastre: RPO e RTO

- **RPO:** quanto dado posso perder. **RTO:** quanto tempo posso ficar fora. Quem decide é o negócio, por
  tipo de dado.

| Estratégia | RPO | RTO | Custo |
|---|---|---|---|
| Backup e restauração | Intervalo do backup | Horas | Baixo |
| Backup + WAL contínuo (PITR) | Segundos a minutos | Horas | Baixo a médio |
| Base replicada, app desligado (*pilot light*) | Segundos | Dezenas de minutos | Médio |
| Cópia reduzida ligada (*warm standby*) | Segundos | Minutos | Alto |
| Ativo-ativo | Quase zero | Quase zero | Muito alto, e o conflito é seu |

As quatro estratégias são da AWS [norma]; a linha do PITR e as ordens de tempo são estimativas nossas
[julgamento].

- **Backup que nunca foi restaurado não existe.** Ensaie, cronometre: o tempo medido é o seu RTO.
- Regra 3-2-1: três cópias, em dois meios, uma fora do local. Uma delas fora do alcance de quem invadir
  o servidor.
- O backup inclui os **segredos e a configuração**, guardados à parte, ou não há o que ligar.
- Réplica protege de máquina quebrada; backup, de erro humano. Precisa dos dois.

## Segurança é arquitetura

- **Desenhe as fronteiras de confiança** no diagrama e, em cada seta que as cruza, aplique STRIDE:
  fingir identidade, adulterar, negar autoria, vazar, derrubar, ganhar privilégio. [norma: Microsoft]
- **O cliente é território do adversário.** Permissão, limite e validação ficam no servidor.
- **Menor alcance:** cada peça com a sua credencial, só com o que precisa. Pergunte: se esta peça for
  tomada, o que mais cai?
- **Rede interna não é prova de identidade.** Entre serviços, assine ou autentique, com prazo contra
  repetição.
- **Segredo tem dono, lugar e jeito de trocar** sem parar o sistema (aceite o velho e o novo por um tempo).
- O painel de administração e o soquete do Docker valem o servidor inteiro. Trate-os assim.
- **Ataque de negação:** a porta UDP da mídia mostra o endereço do servidor e não passa pelo túnel nem pela
  proteção HTTP. Em casa, um ataque derruba a internet da casa. Decida antes: filtro do provedor, limite por
  origem, e mídia em datacenter com proteção incluída.
- Guarde menos: o dado que não existe não vaza. Prazo de retenção é requisito de arquitetura (LGPD).
