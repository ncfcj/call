# 3. Estilos: como dividir o sistema

Sumário: [duas divisões](#duas-divisões-diferentes) · [quadro](#quadro-dos-estilos) ·
[monólito modular](#o-padrão-monólito-modular) · [quando extrair](#quando-tirar-um-serviço) ·
[cortes](#onde-cortar) · [comunicação](#como-as-partes-conversam) · [eventos](#eventos) ·
[contratos](#contratos)

## Duas divisões diferentes

- **Lógica:** módulos com fronteira no código. Dá clareza e independência de mudança. Custo baixo.
- **Física:** processos separados pela rede. Dá escala, falha e deploy independentes. Custo alto.

A maior parte do que se espera de microsserviços vem da divisão **lógica**. Faça essa primeiro; a física
só onde houver motivo que a lógica não resolve.

## Quadro dos estilos

| Estilo | Serve quando | Sofre quando |
|---|---|---|
| **Em camadas** | Sistema pequeno, um time, CRUD | Uma mudança de negócio atravessa todas as camadas |
| **Monólito modular** | O padrão. Domínio em descoberta, equipe pequena ou média | Fronteira sem fiscal vira lama; uma parte exige escala muito diferente |
| **Microkernel** (núcleo e plugins) | Produto com extensões, clientes, regiões | O contrato do plugin muda sempre |
| **Pipeline** | Transformação em etapas: áudio, vídeo, ETL, compilador | Precisa de resposta interativa ou volta entre etapas |
| **Baseado em serviços** (poucos e grandes) | Duas ou três partes com ritmo ou escala diferentes | O banco compartilhado vira o acoplamento |
| **Orientado a eventos** | Muitos interessados no mesmo fato; picos; reação assíncrona | Fluxo precisa de resposta imediata ou de ordem global; depurar |
| **Microsserviços** | Muitas equipes entregando ao mesmo tempo, domínio estável, operação madura | Equipe pequena, fronteira incerta, transação entre partes |
| **Baseado em espaço** (dados em memória replicada) | Pico extremo e imprevisível | Dado que não pode divergir; custo |
| **Serverless** | Carga rara ou em rajadas, tarefa curta | Conexão longa, latência estável, uso constante (sai caro) |
| **Células** | Limitar o estrago: cada célula é o sistema inteiro para uma fatia | Muita operação entre fatias; pouca automação |

Os nomes seguem Richards e Ford [livro]; células, da AWS [norma]. Sistemas reais misturam: o Call é um
monólito modular (o `server`) com **um** serviço extraído (o Nexus), o que está mais perto de "baseado
em serviços" do que de microsserviços. [código]

## O padrão: monólito modular

Fowler, com ressalva de que a evidência é de relatos: quase todas as histórias de sucesso com
microsserviços começaram num monólito que cresceu, e quase todas as que começaram já divididas acabaram
em apuros. [relato: MonolithFirst] Os dois motivos dele continuam valendo: no começo não se sabe se o
produto presta, e não se sabe onde ficam as fronteiras. Mover uma fronteira dentro de um processo é uma
refatoração; entre serviços, é um projeto.

Um monólito só é modular se:

- Cada módulo tem **uma** porta de entrada pública e o resto é privado (em Rust: `pub` só no que é
  contrato; crate separado quando o compilador precisa fiscalizar).
- Cada tabela tem **um** módulo dono. Os outros pedem a ele.
- O grafo de dependências não tem ciclo, e o CI prova.
- Dá para testar o módulo sozinho.

O caso da Shopify avisa: encapsular sem arrumar o grafo adianta pouco, e regra imposta sem ferramenta
nem entendimento gera interface de enfeite. [relato]

**Um monólito escala na horizontal** se não guarda estado no processo. "Monólito" não quer dizer "uma
instância".

## Quando tirar um serviço

Exija pelo menos um motivo concreto:

| Motivo | Exemplo |
|---|---|
| **Recurso diferente** | Mídia gasta banda e pacotes; o chat gasta conexões e banco |
| **Isolar falha** | O pânico ou o vazamento de um não pode levar o outro |
| **Lugar diferente** | A mídia precisa ficar perto do usuário; a conta, não |
| **Ritmo de deploy** | Uma parte sobe todo dia; a outra não pode reiniciar em chamada |
| **Fronteira de segurança** | Processar arquivo hostil longe das senhas |
| **Equipe independente** | Outra equipe, com outra agenda |

"O código está bagunçado" **não** é motivo: a bagunça vai junto e ganha rede no meio.

Antes do primeiro serviço, tenha [relato: Fowler, MicroservicePrerequisites]: máquina nova em horas,
monitoramento básico, deploy rápido por pipeline e quem desenvolve cuidando do que roda. Some:
correlação de logs entre serviços e contrato versionado.

**Quanto custa cada serviço a mais:** latência, falha parcial, serialização, autenticação entre
serviços, versão de contrato, deploy, painel, alerta, ambiente local. É o "prêmio" do microsserviço, e
ele só se paga em sistema complexo demais para um monólito. [relato: Fowler, MicroservicePremium]

Também se junta de volta: uma equipe do Prime Video trocou funções orquestradas por um processo só e
relatou 90% menos custo, num serviço que passava dados pesados entre etapas. [relato] A lição não é
"monólito vence", e sim **não ponha rede no meio de um caminho de dados quente**.

## Onde cortar

Corte onde a conversa é **pouca e estável**.

- Junte o que muda junto e o que precisa da **mesma transação**. Se duas partes precisam de transação
  entre si, são uma parte.
- Separe planos: **controle** (quem pode, configuração, estado) e **dados** (o tráfego pesado). O plano
  de dados deve seguir funcionando com o de controle parado.
- Teste do corte: conte quantas chamadas um caso de uso comum fará entre as partes. Mais de uma ou
  duas síncronas em série é sinal de corte errado.
- Teste do deploy: se um lado não sobe sem o outro, não separou.

O **cubo de escala** (AKF) resume os três jeitos de crescer [livro: Abbott e Fisher]:

| Eixo | O quê | Resolve | Não resolve |
|---|---|---|---|
| **X** | Cópias iguais atrás de um balanceador | Vazão sem estado | Dado que cresce; escrita |
| **Y** | Dividir por função | Recursos diferentes; equipes | É o mais lento de fazer |
| **Z** | Dividir por fatia (cliente, sala, região) | Dado e escrita; isolar falha | Operação que cruza fatias |

Ordem usual: máquina maior, X, depois Y só onde o recurso difere, e Z quando dado ou escrita não cabem.
Se existe uma chave natural (sala de voz, por exemplo), Z pode vir antes e ser o mais barato dos três.

## Como as partes conversam

| Forma | Use | Cuidado |
|---|---|---|
| **Chamada na memória** | Sempre que der | |
| **Síncrona** (HTTP, gRPC) | Quem pede precisa da resposta agora | Disponibilidades se multiplicam; exige timeout |
| **Fila** (um consumidor por item) | Trabalho que pode esperar; absorver pico | Atraso invisível; precisa de limite e idempotência |
| **Pub/sub sem guardar** | Avisar quem está ouvindo agora | Quem não ouvia, perdeu |
| **Log durável** (Kafka, JetStream) | Vários leitores, releitura, histórico | Operação; ordem só por partição |

Pergunta que decide: **quem publica precisa saber se deu certo?** Se sim, é chamada. Se não, é evento.

## Eventos

"Orientado a eventos" junta quatro coisas diferentes [relato: Fowler, 2017]:

1. **Notificação:** "algo mudou, venha ver". Desacopla; o fluxo todo fica difícil de enxergar.
2. **Evento com o estado:** traz os dados, e o leitor não precisa perguntar. Cria cópias que atrasam.
3. **Event sourcing:** o log de eventos é a verdade, e o estado é recalculado. Ganha auditoria e
   passado; paga em versão de evento, reprocessamento e apagamento de dados pessoais (LGPD).
4. **CQRS:** modelos separados para ler e escrever. Fowler registra que costuma ser mal usado.

Os dois últimos valem para **uma parte** do sistema que os peça, nunca para tudo. Evento que manda
alguém fazer algo é um comando disfarçado: chame pelo nome.

## Contratos

- **Só acrescente.** Campo novo é opcional; campo desconhecido é ignorado; enum tem um "outro". Remover
  ou mudar o sentido é quebra.
- Cliente instalado na máquina do usuário **não atualiza junto**: o servidor precisa aceitar a versão
  anterior pelo tempo que ela viver. Escreva esse tempo.
- Quebra necessária: expandir, migrar, contrair ([cap. 9](09-evoluir.md)).
- Todo comportamento observável vira contrato de alguém, mesmo sem estar documentado (lei de Hyrum).
- Teste o contrato dos dois lados no CI. Um crate de tipos compartilhado ajuda, mas só garante que os
  dois lados **compilam** juntos; não prova que versões diferentes se entendem no ar.
