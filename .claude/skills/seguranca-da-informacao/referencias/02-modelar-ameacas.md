# 02. Modelar ameaças

Pensar no ataque antes do código. Uma página basta para uma função; o que se descobre aqui custa uma frase para corrigir, e
depois custa uma migração.

## As quatro perguntas

[norma: G11; livro: L4]

1. **O que estamos construindo?** Um desenho com quem fala com quem.
2. **O que pode dar errado?** Use o STRIDE abaixo.
3. **O que vamos fazer a respeito?** Corrigir, diminuir, transferir ou aceitar.
4. **Fizemos direito?** Um teste por resposta.

## Passo a passo

1. **Desenhe** caixas (processos), cilindros (dados), pessoas e setas. Marque as **fronteiras de confiança**: internet →
   server, server → banco, app comum → processo de administrador, PR → esteira.
2. **Liste os ativos** que passam por ali: sessão, mensagem, imagem, IP, chave, controle do PC.
3. Em **cada seta que cruza fronteira**, passe as seis letras.
4. Escreva cada ameaça como frase: *"[quem], por [onde], consegue [o quê], porque [brecha]"*.
5. Dê a nota de chance e estrago ([01](01-fundamentos.md)) e escolha a resposta.
6. Ponha na spec, na seção de segurança, com o teste de cada uma.

| STRIDE | Quebra | Pergunta | Defesa típica |
|---|---|---|---|
| **S**poofing: fingir ser outro | Autenticidade | Como sei quem mandou? | Sessão, assinatura, conferir o processo do outro lado |
| **T**ampering: adulterar | Integridade | E se mudarem no caminho ou no disco? | TLS, HMAC, assinatura, restrição no banco |
| **R**epudiation: negar que fez | Rastreabilidade | Dá para provar quem fez? | Registro da ação com autor e hora |
| **I**nformation disclosure: vazar | Confidencialidade | O que a resposta, o erro, o tempo e o log contam? | Responder só o necessário, "não encontrado" |
| **D**enial of service: derrubar | Disponibilidade | Qual o pedido mais caro? | Tetos, cotas, prazos |
| **E**levation: ganhar poder | Autorização | Dá para pular a conferência? | Negar por padrão, menor privilégio |

Para dado pessoal, some três perguntas: preciso guardar isto? por quanto tempo? quem consegue ligar isto a uma pessoa?

## Abuso também é ameaça

O usuário legítimo pode usar a função **como foi feita** para prejudicar outro. Num app de conversa isso é mais comum que
invasão:

- Quem recebe pode recusar, silenciar, bloquear?
- A pessoa bloqueada consegue chegar por outro caminho (outro servidor, chamada, som de entrada)?
- Dá para insistir sem limite? Dá para assustar, piscar a tela ou tocar alto?
- A função mostra onde a pessoa está, quando está ou qual é o IP dela?
- Quem saiu ou foi expulso ainda recebe alguma coisa?

## Exemplo 1: enviar imagem no chat

| Ameaça | Letra | Resposta |
|---|---|---|
| Arquivo pequeno que vira gigabytes ao abrir | D | Conferir largura e altura **antes** de decodificar; poucas decodificações por vez |
| Falha no decodificador executa código | E | Decodificador em Rust; no cliente também; formatos mínimos |
| Arquivo que é imagem e HTML ao mesmo tempo | E | Refazer a imagem; `nosniff`; `attachment` |
| Localização dentro da foto | I | Refazer a imagem apaga os metadados |
| Baixar imagem de canal em que não está | I | A rota confere o membro, não só o id |
| Encher o disco | D | Cota por pessoa e no total; prazo |
| Conteúdo ilegal | abuso | Denúncia, remoção, registro do autor |

## Exemplo 2: controlar a tela de outra pessoa

| Ameaça | Letra | Resposta |
|---|---|---|
| Alguém da sala controla sem ser convidado | S, E | A permissão é de **um** participante, dada pelo host, conferida **no host** |
| Golpista convence a pessoa a liberar | abuso | Dizer na tela quem controla e o que isso permite; nunca aceitar sozinho |
| Host não percebe que ainda é controlado | I | Faixa sempre visível e atalho que corta na hora |
| Conexão cai com a tecla apertada | T | Soltar tudo ao encerrar, por qualquer motivo |
| O processo de administrador obedece a outro programa | E | Canal local com nome imprevisível, conferência do processo, aceitar só ações do protocolo |
| Convidado mexe na própria permissão | E | Janelas do app fora do alcance do controle |

## Exemplo 3: link com prévia, buscada pelo servidor

A função obriga o servidor a visitar o endereço que um estranho escolheu. Isso é SSRF por definição: veja a receita em
[06](06-entradas-e-injecao.md). Além disso, a prévia mostra ao dono do site **quando** o link foi postado e o IP do servidor,
que pode ser o da casa. A alternativa é não ter prévia.

## Sinais de que falta modelo

- "Só o nosso app chama essa rota."
- "Depois a gente põe a permissão."
- "O cliente já valida."
- "É só para administrador" (e quem é administrador? conferido onde?).
- Função nova com parâmetro `url`, `path`, `html`, `role`, `user_id` ou `is_admin` vindo do cliente.

Fontes: G11, G12, L3, L4.
