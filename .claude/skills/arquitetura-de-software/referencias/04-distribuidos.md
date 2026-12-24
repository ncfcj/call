# 4. Sistemas distribuídos

Sumário: [as falácias](#as-oito-falácias) · [falha parcial](#falha-parcial) · [tempo e ordem](#tempo-e-ordem) ·
[CAP e PACELC](#cap-e-pacelc) · [consistência](#modelos-de-consistência) · [consenso](#consenso) ·
[travas](#travas-distribuídas) · [entrega](#entrega-e-idempotência) · [estado](#onde-guardar-o-estado)

Ponto de partida: **não distribua o que cabe em uma máquina.** Tudo abaixo é o preço de ter duas.

## As oito falácias

A rede é confiável; a latência é zero; a banda é infinita; a rede é segura; a topologia não muda; há
um só administrador; transportar não custa; a rede é homogênea. São todas falsas. [relato: Deutsch e
Gosling] Passe um desenho por elas e anote onde ele supõe cada uma.

## Falha parcial

Dentro de um processo, tudo funciona ou tudo cai. Entre dois, um lado pode estar certo de algo que o
outro nega. De uma chamada sem resposta não se sabe se o pedido não chegou, se o outro morreu antes ou
depois de fazer, ou se só está lento.

- **Não dá para distinguir morto de lento.** Todo detector de falha é um prazo, e o prazo troca engano
  por demora. O resultado FLP prova que, numa rede sem prazo garantido, nenhum algoritmo determinístico
  sempre chega a consenso se um processo pode falhar. [estudo: Fischer, Lynch e Paterson, 1985] Na
  prática, usam-se prazos e aceita-se parar em vez de errar.
- **Um processo pode pausar em qualquer ponto** (coletor de lixo, VM suspensa, disco) e voltar achando
  que nada aconteceu. É assim que dois "líderes" escrevem ao mesmo tempo.
- **Falhas são correlacionadas.** Mesmo deploy, mesma energia, mesmo certificado vencido.

## Tempo e ordem

- Relógio de parede **anda para trás** e difere entre máquinas. Use-o para mostrar horas. Para medir
  duração, use o monotônico, que só vale dentro da mesma máquina.
- "Quem gravou por último vence" pelo relógio perde escrita em silêncio.
- Ordem confiável vem de **um escritor** (número de sequência), de relógio lógico (Lamport) ou de vetor
  de versões, quando é preciso saber que duas escritas foram concorrentes. [estudo: Lamport, 1978]
- **Ordem global é cara e raramente necessária.** Ordem **por chave** (por canal, por sala) quase sempre
  basta e deixa particionar.
- UUIDv7 ordena por tempo com a precisão do relógio de quem o gera: ótimo para índice e página. Com
  vários geradores, não é ordem de acontecimento, e um cursor "depois do id X" pode pular uma linha que
  nasceu antes e foi gravada depois. Vale até com um gerador, se duas transações terminam fora de ordem.

## CAP e PACELC

**CAP, do jeito certo:** quando a rede se parte, cada operação escolhe entre responder (com risco de
divergir) ou recusar (ficando indisponível). "Escolha 2 de 3" engana: partição não é opcional, a
escolha é por operação e as propriedades são graduais. [relato: Brewer, 2012] Para ele, partição é, na
prática, **um prazo que estourou**: ao decidir, você cancela ou segue.

**PACELC** completa: se há partição (P), A ou C; **senão (E)**, latência (L) ou C. [estudo: Abadi, 2012]
O "senão" pesa mais no dia a dia, porque replicar com garantia custa uma ida e volta em toda escrita.

Pergunte por operação, não por sistema:

| Operação | Se estiver isolado | Por quê |
|---|---|---|
| Login, permissão, expulsar | Recusar | Aceitar errado é falha de segurança |
| Mandar mensagem | Guardar no cliente e tentar depois | Repetir é seguro com id do cliente (o Call ainda não tem: [cap. 8](08-escalar-o-call.md), ponto 9) |
| Presença, "digitando" | Mostrar o último estado, ou nada | Errar não custa quase nada |
| Continuar uma chamada em andamento | Continuar | O plano de dados não depende do de controle |

Ao sair do modo isolado, há trabalho: juntar os dois lados e **compensar** o que não devia ter
acontecido. Se você não sabe como juntar, escolha recusar.

## Modelos de consistência

A ordem é **parcial** [norma: jepsen.io]. No topo, o serializável estrito, que se abre em dois ramos sem
comparação entre si: transações (serializável → *snapshot* → *Read Committed*) e um objeto (linearizável →
causal → ler o que escrevi). Linearizável, serializável e *snapshot* não ficam totalmente disponíveis numa
partição.

| Modelo | Promessa | Preço |
|---|---|---|
| **Serializável estrito** | Transações em sequência, respeitando o tempo real | Coordenação sempre |
| **Linearizável** (um objeto) | Depois que a escrita voltou, todos leem o novo | Ida e volta à maioria, ou ao líder |
| **Serializável** | Equivale a *alguma* sequência | Transação pode abortar; repita |
| **Snapshot** | Lê uma foto coerente | Permite *write skew* |
| **Causal** | Ninguém vê a resposta antes da pergunta | Rastrear dependências |
| **Ler o que escrevi**, leitura monotônica | O próprio usuário não vê voltar no tempo | Prender a sessão a uma cópia |
| **Eventual** | Um dia converge | O programador lida com o resto |

O **C** de CAP (linearizável), o **C** de ACID (regras do domínio) e "consistência" de cache são três
coisas. Pergunte qual.

Na prática:

- O padrão do Postgres é *Read Committed*: duas consultas da mesma transação podem ver dados
  diferentes. "Leio, decido e gravo" precisa de `UPDATE ... WHERE` condicional, `SELECT ... FOR UPDATE`,
  restrição no banco ou nível `SERIALIZABLE` com repetição.
- **Restrição no banco ganha de verificação no código.** O índice único não tem corrida.
- Réplica assíncrona é eventual. O sintoma é "salvei e não apareceu".

## Consenso

Para várias máquinas concordarem em **um** valor (quem é o líder, qual a configuração): Raft ou Paxos.

- Maioria: 3 nós aguentam perder 1; 5 aguentam 2. Sem maioria, param, mas não respondem errado.
  [norma: raft.github.io]
- Dois nós **não** dão tolerância: perdeu um, perdeu a maioria. Um desempate num terceiro lugar resolve.
- Número par não ajuda: 4 aguentam 1, como 3.
- Consenso é para **poucos dados que mudam pouco**. Não ponha mensagens de chat nele.
- Não escreva o seu. Use etcd, Consul, ZooKeeper, ou o próprio Postgres enquanto ele for um só.

## Travas distribuídas

Pergunte primeiro **para que serve** [relato: Kleppmann, 2016]:

- **Eficiência** (não fazer o trabalho duas vezes): qualquer trava serve; se falhar, repete-se à toa.
- **Correção** (dois juntos estragam o dado): trava com prazo **não basta**, porque o dono pode pausar,
  perder a trava e acordar escrevendo. Precisa de **fencing token**: número que só cresce, enviado em
  cada escrita, e o destino recusa o menor.

Antes da trava, tente não precisar dela: índice único, atualização condicional, um dono por chave, ou
`SELECT ... FOR UPDATE SKIP LOCKED` para dividir trabalho. `pg_advisory_lock` resolve "só uma instância
roda esta tarefa" enquanto houver um só Postgres primário.

## Entrega e idempotência

| Garantia | Como | Risco |
|---|---|---|
| No máximo uma vez | Manda e esquece | Perde |
| Pelo menos uma vez | Repete até confirmar | Duplica |
| "Exatamente uma vez" | Pelo menos uma vez **+ efeito idempotente** | Só vale onde o efeito e o registro são gravados juntos |

Regras para tornar um pedido repetível [relato: AWS Builders' Library]:

1. Quem pede gera um id **antes** da primeira tentativa e o reusa em todas.
2. O servidor grava o id e o efeito **na mesma transação**.
3. A repetição recebe resposta equivalente à primeira, não um erro de "já existe".
4. Mesmo id com conteúdo diferente é erro.
5. O registro do id vive mais que a última repetição possível.

Preferível a tudo isso: operação naturalmente idempotente. "Ficar mudo" (estado) em vez de "alternar
mudo" (mudança).

**Buraco na sequência:** em entrega sem garantia, o receptor precisa **perceber** que perdeu. Número de
sequência por canal, e, na falha, buscar o que falta na fonte da verdade. Sem isso, a perda é silenciosa.

## Onde guardar o estado

Para cada estado, responda: quem é o **dono**, quem tem **cópia**, quanto a cópia pode atrasar e como se
**reconstrói** se sumir.

| Tipo | Exemplo | Lugar |
|---|---|---|
| Durável | Mensagens, contas | Banco, com backup |
| Derivado | Contagem, busca, cache | Onde for rápido; tem de poder ser refeito |
| Efêmero | Presença, "digitando" | Memória do dono da conexão; some com ela |
| De sessão | Login | Token assinado ou banco; nunca só a memória de um nó |

Serviço **sem estado** quer dizer: qualquer instância atende qualquer pedido, e matar uma não perde
nada. Conexão aberta é estado: por isso WebSocket e mídia escalam diferente de HTTP ([cap. 7](07-tempo-real.md)).
