# 10. Casos: o que fizeram e o que aprender

Leia pelo **problema**, não pela ferramenta. Quase todos têm uma carga milhares de vezes maior que a nossa.

| Caso | O problema | O que fizeram | A lição que serve em qualquer escala |
|---|---|---|---|
| **Discord, chat** (2017) | Enviar a 30 mil num servidor levava de 0,9 a 2,1 s | Agruparam destinatários por nó e dividiram o envio entre trabalhadores | O custo está no fan-out; agrupe por destino |
| **Discord, queda em cascata** (2017) | Milhões de sessões repetindo pedidos a 10 processos | Contador de pedidos em aberto; passou, falha na hora | Limite de concorrência no cliente evita o laço de repetições |
| **Discord, servidores gigantes** (2023) | Trabalho cresce com o quadrado | Conexões passivas (−90%) e repassadores de até 15 mil sessões | Primeiro não faça o trabalho; depois divida |
| **Discord, mensagens** (2023) | Partição quente e pausas do coletor no Cassandra | Serviço em Rust que junta pedidos iguais, roteia pelo canal; ScyllaDB; migração com gravação dupla e comparação | Coalescer pedidos valeu por si; p99 do histórico de 40–125 ms para 15 ms |
| **Discord, voz** (2018) | 2,6 milhões falando ao mesmo tempo | SFU próprio; cada servidor em **um** nó, o menos usado da região; registro com prazo | Espalhar salas vai muito longe sem cascata. ~85 kbps por pessoa [conta] |
| **Discord, voz na borda** | Gente longe das ~30 cidades | SFU nas máquinas da borda da Cloudflare, com avanço lento e volta | Perto não basta: a rota decide. Tenha capacidade antiga para voltar |
| **Slack** (2023) | Mensagem para o mundo em ~500 ms | Porteiros regionais, servidores de canal por hash consistente, reposição em menos de 20 s | Separe quem segura conexão de quem tem o estado do canal |
| **LiveKit** (2022) | Sala presa a um nó | Malha de SFUs; presença em toda parte, mídia só onde há ouvinte; cada nó é a autoridade sobre os seus | Dono único por dado elimina conflito |
| **Notion** (2021) | Postgres com CPU no teto e `VACUUM` travado | 480 shards lógicos em 32 bancos, por espaço de trabalho; gravação dupla, cópia, leitura sombra | Escolha a chave cedo; muitos lógicos em poucos físicos |
| **Figma** (2020–24) | Crescimento de ~100× | Réplicas, cache, ~12 bancos por função, sharding por grupos de tabelas | Suba a escada; separe virada lógica de física |
| **Shopify** (2020) | 2,8 milhões de linhas, tudo depende de tudo | Monólito modular com verificação estática no PR | Fronteira sem ferramenta some; regra imposta não ensina |
| **Stack Overflow** (2016, 2022) | Milhares de pedidos por segundo | Um monólito em 9 servidores web, ociosos | Cuidar de desempenho adia arquitetura |
| **Prime Video**, uma equipe (2023) | Funções orquestradas travavam a 5% da carga esperada | Um processo só; relatam −90% de custo | Não passe dado pesado pela rede entre passos |
| **Recall.ai** (2025) | Banco parava com CPU ociosa | Era a trava do `NOTIFY` no commit; tiraram-no do caminho | Banco lento sem recurso saturado é contenção |
| **Phoenix** (2015) | Quantas conexões cabem? | 2 milhões numa máquina, tirando um gargalo por vez: descritores, temporizador, estrutura, um processo central | O gargalo anda. Meça, conserte, meça |

## Padrões que se repetem

1. **Todos começaram simples** e mudaram com um limite medido na mão.
2. **A chave de divisão saiu do domínio**: canal, servidor, espaço de trabalho, sala.
3. **Conexão, estado e dado durável** acabam em camadas separadas.
4. **A migração foi mais difícil que o destino.** Onde houve mudança de banco (Notion, Discord),
   gravação dupla e comparação aparecem sempre.
5. **Fazer menos trabalho** rendeu mais que fazer o mesmo em mais máquinas.
6. **Reconexão e repetição transformam lentidão em queda** (Discord, 2017). Mas vários limites apareceram na
   carga normal: trava, `VACUUM`, fan-out.

## Como usar um caso numa decisão

Responda antes de citá-lo: a carga deles é parecida, em número **e** em formato? O problema é o nosso? Quantas
pessoas operam aquilo? O que eles dizem que fariam diferente? Se não souber responder, o caso é inspiração,
não argumento. Texto de blog de empresa também é vitrine: raramente conta o que deu errado.
