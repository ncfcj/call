# Entrega contínua (CD)

- **Entrega contínua:** o software está sempre pronto para ir ao ar, e publicar é uma decisão de um clique.
- **Implantação contínua:** cada mudança que passa na esteira vai ao ar sozinha. Exige a primeira. [artigo]
- **Deploy:** pôr a versão nova rodando. **Release:** o usuário passa a ter a mudança.

Aplicativo instalado é diferente de servidor: a versão velha continua nas máquinas por dias ou meses. Você não controla
quando todos atualizam, então **o servidor tem de aceitar versões antigas do aplicativo**.

## Regras da esteira

1. **Compile uma vez.** O artefato testado é o publicado. Identifique pelo commit ou pelo *digest*, nunca por `latest`.
2. **Mesmo processo em todo ambiente.** Muda a configuração, não o script.
3. **Configuração fora do artefato**, segredos fora do git.
4. **Verifique depois de publicar** com uma checagem que passa por banco e dependências.
5. **Um deploy por vez** no mesmo ambiente, e nunca cancelado no meio.
6. **Rastreável:** dá para responder "que commit está no ar, desde quando, quem pediu?".
7. **Repetível:** rodar o mesmo deploy duas vezes não estraga nada (*idempotência*).

## Estratégias

| Estratégia | Como | Volta | Custo | Cabe em |
|---|---|---|---|---|
| Recriar | Para a velha, sobe a nova | Subir a anterior | Queda de segundos | Uma máquina, uso pequeno |
| Gradual (*rolling*) | Troca uma instância por vez | Lenta | Duas versões convivem | Várias instâncias |
| Azul-verde | Duas completas, vira o tráfego | Imediata | Dobro de recurso | Troca crítica |
| Canário | Parte do tráfego na nova, compara | Rápida, dano pequeno | Precisa de volume e métrica | Muitos usuários |
| Sombra | Copia o tráfego, descarta a resposta | Não se aplica | Cuidado com efeitos colaterais | Reescrita |
| Feature flag | Código no ar, desligado | Desligar | Flag é dívida | Mudança de comportamento |

O livro de SRE define canário como implantação parcial e limitada no tempo, seguida de avaliação. [livro] Com 10 usuários, um
canário estatístico não diz nada: use flag por pessoa, ou versão de teste para quem aceitou.

**Conexão de longa duração** (WebSocket, chamada): trocar o processo derruba todo mundo. Opções: avisar e deixar drenar,
reconexão automática com espera sorteada (senão todos voltam no mesmo segundo), ou publicar com ninguém em chamada.

## Voltar

| Caminho | Use quando |
|---|---|
| Voltar a versão (*rollback*) | A anterior ainda funciona com os dados atuais. É o padrão |
| Desligar a flag | A mudança está atrás de uma |
| Consertar para a frente (*roll forward*) | A migração impede voltar, ou o conserto é trivial e testado |

Decida pelo **efeito no usuário**: se está pior que antes, volte agora e investigue depois. Guarde a imagem anterior na
máquina e ensaie a volta de tempos em tempos. Tag de git não volta: publique uma correção com número maior.

## Banco de dados

A volta do código não desfaz a migração. Regra: **a versão anterior precisa funcionar com o esquema novo**. Faça em etapas
(*expand and contract*): [artigo]

| Etapa | Deploy | Exemplo: renomear `nome` para `apelido` |
|---|---|---|
| 1. Expandir | A | Cria `apelido`, aceitando nulo. Código escreve nas duas, lê a antiga |
| 2. Preencher | A | Copia em lotes pequenos, fora da transação do deploy |
| 3. Virar | B | Código lê a nova e segue escrevendo nas duas |
| 4. Contrair | C, dias depois | Para de escrever na antiga; no deploy seguinte, apaga |

Se C falhar antes de apagar, voltar para B é seguro. Quem pula a etapa 4 fica com as duas para sempre.

**Perigos no PostgreSQL** [oficial]
- `ALTER TABLE` pega trava exclusiva. Mesmo rápido, espera quem está na frente **e bloqueia quem vem atrás**. Defina `lock_timeout`
  curto e tente de novo.
- `CREATE INDEX` trava escrita; `CONCURRENTLY` não, mas não roda em transação e pode deixar índice inválido se falhar.
- Coluna nova com valor padrão constante é rápida desde a versão 11. Padrão calculado por linha reescreve a tabela.
- Chave estrangeira e `CHECK`: crie com `NOT VALID` e rode `VALIDATE CONSTRAINT` depois. Para `NOT NULL` até a versão 17, valide
  antes um `CHECK (coluna IS NOT NULL)`: com ele, o `SET NOT NULL` não relê a tabela. A 18 aceita `NOT NULL ... NOT VALID`.

**A ferramenta também pode barrar a volta.** Muitas conferem o histórico ao subir e recusam um banco com migração que o programa não
conhece: é o caso da versão anterior. Teste a volta **com** migração, não só a volta comum.

Outras regras: migração publicada não se edita; teste contra uma cópia com volume parecido; faça backup antes de apagar
coluna ou tabela.

## Compatibilidade entre versões

- **Só some:** campo novo é opcional; nunca mude o sentido de um existente.
- **Leitor tolerante:** ignore campo e tipo de evento desconhecidos.
- **Ordem do deploy:** servidor que aceita o novo primeiro, cliente que o usa depois. Para remover, ao contrário.
- Defina a **versão mínima** suportada e tenha como exigi-la, com mensagem clara.

## Feature flag

Há quatro tipos, com vidas diferentes: de release (dias ou semanas), de experimento (semanas), de operação (chave de
emergência, pode ser permanente) e de permissão (anos). [artigo]

- Decida num lugar só; não espalhe `if`.
- Toda flag de release nasce com data de remoção.
- Valor padrão seguro quando o serviço de flags não responde.
- Não reaproveite o nome de uma flag antiga. O caso Knight Capital, de cerca de 460 milhões de dólares, juntou flag
  reaproveitada com código velho num servidor que ficou sem o deploy.

## Publicar aplicativo de desktop e celular

- **Assine** o instalador e confira a assinatura no atualizador, com a chave pública embutida no aplicativo.
- O atualizador é o pedaço mais crítico: se ele quebrar, não há como consertar à distância. Teste **da versão publicada
  para a nova**, não só a instalação limpa.
- Publique os arquivos antes do manifesto que o aplicativo consulta. Assim ninguém baixa pela metade.
- Tenha como **parar** uma versão ruim: voltar o manifesto só protege quem ainda não atualizou.
- Canais separados (teste e estável), e um rastro de qual versão cada pessoa usa.

## Antes de publicar

- [ ] CI verde **deste** commit, e ele está na principal
- [ ] A versão que está no ar funciona com o banco e o protocolo novos
- [ ] Sei o comando de voltar e o artefato anterior existe
- [ ] Sei que sinal olhar nos próximos 15 minutos
- [ ] Ninguém no meio de algo que o deploy derruba, ou foi avisado

Fontes deste capítulo: [bibliografia](bibliografia.md#integração-entrega-e-ciclo-de-vida).
