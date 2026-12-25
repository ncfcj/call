# 01. Fundamentos

Conteúdo: o que proteger · vocabulário · quem ataca · princípios · risco · por onde começar.

## O que se protege

| Propriedade | Pergunta | Quando falha |
|---|---|---|
| **Confidencialidade** | Só quem deve lê? | Vazamento de mensagens |
| **Integridade** | Só quem deve muda, e a mudança se nota? | Instalador trocado |
| **Disponibilidade** | Funciona quando precisam? | Chamada derrubada |
| **Autenticidade** | É mesmo quem diz ser? | Conta tomada |
| **Rastreabilidade** | Dá para saber quem fez? | Moderação sem registro |
| **Privacidade** | A pessoa controla o que se sabe dela? | Horário e IP expostos |

Elas competem. Trancar a conta depois de cinco erros protege a senha e dá a qualquer um o poder de trancar o dono para fora.
Escolha pensando em quem abusa **da defesa**.

## Vocabulário

- **Ativo:** o que tem valor. **Ameaça:** quem ou o que pode estragar. **Vulnerabilidade:** a brecha.
  **Risco:** a chance vezes o estrago.
- **Superfície de ataque:** tudo que recebe dado de fora. Cada rota, formato e porta conta. Diminuir vale mais que vigiar.
- **Fronteira de confiança:** a linha em que o dado passa de um dono a outro. É ali que se valida.
- **Autenticação** diz quem é. **Autorização** diz o que pode. São conferências separadas, e a segunda falha mais.
- **CVE** é uma falha específica; **CWE** é o tipo dela; **CVSS** é a gravidade teórica; **EPSS** é a chance de ser
  explorada; **KEV** é a lista do que já é. Como usar juntos: [capítulo 13](13-revisar-e-testar.md).
- **Exploração sem conhecimento prévio** (*zero-day*): atacam antes de existir correção.

## Quem ataca

| Atacante | Quer | Como chega | O que o para |
|---|---|---|---|
| Robô que varre a internet | qualquer máquina | falha conhecida, senha vazada | atualizar, expor menos, segundo fator |
| Usuário curioso ou mal-intencionado | ver ou mudar o que não é dele | troca o id no pedido | autorização por objeto |
| Conhecido com raiva | derrubar, expor, incomodar | convite, IP, engenharia social | expulsão que vale na hora, limites, não mostrar IP |
| Criminoso organizado | dinheiro, contas | phishing, dependência trocada | passkey, espera de versão, cópia de segurança |
| Quem já teve acesso | o que ainda alcança | token que ninguém revogou | validade curta, revogação |
| Estado | alvo específico | cadeia de fornecimento | fora do nosso alcance; reduza o estrago |

Um projeto pequeno não é "sem importância". Robôs não escolhem pelo tamanho, e um app instalado em vários PCs, com
atualização automática, é um caminho para todos eles.

**O que mais funcionou em 2026** [estudo: E2, resumo de terceiro do relatório da Verizon]: falha explorada como porta de
entrada em 31% das invasões (eram 20%), phishing em 16%, credencial em 13%. Credencial aparece em **alguma** etapa de
39%. Fornecedor envolvido em 48% (eram 30%). A metade das falhas críticas levou 43 dias ou mais para ser corrigida.

## Princípios

Os oito primeiros são de Saltzer e Schroeder, de 1975, e continuam valendo. [estudo: E1]

| Princípio | Em uma linha | No código |
|---|---|---|
| Mecanismo simples | O que não se entende não se revisa | Uma função decide a permissão, não dez |
| Padrão seguro | Sem regra, é "não" | `_ => Err(Proibido)` |
| Conferir sempre | Todo acesso, toda vez | Na rota **e** no evento do WebSocket |
| Projeto aberto | A segurança está na chave, não no segredo do código | Supor que o atacante leu o repositório |
| Separar privilégios | Duas condições para o que é grave | Publicar pede a CI verde **e** a chave |
| Menor privilégio | Só o necessário, pelo tempo necessário | Papel do banco sem ser superusuário |
| Mínimo compartilhado | O que é de todos contamina todos | Um segredo por uso |
| Aceitação humana | Se atrapalha, será contornado | Colar senha tem que funcionar |
| **Defesa em profundidade** | Outra barreira atrás de cada barreira | Validação + parâmetro + papel restrito |
| **Falhar fechado** | Na dúvida, negar | Banco fora do ar não vira "é administrador" |
| **Supor a invasão** | Projete para o dia seguinte | O que o invasor do contêiner alcança? |

"Falhar fechado" tem exceção: quando a disponibilidade é a segurança (alarme, chamada em curso). Decida **por função** e
escreva.

## Risco: decidir com uma conta simples

`risco = chance × estrago`. Para cada problema, dê uma nota de 1 a 3 a cada fator.

| Aumenta a chance | Aumenta o estrago |
|---|---|
| Alcançável pela internet | Atinge todos, não um |
| Não precisa de conta | Executa código ou toma a conta |
| Ferramenta pronta | Não dá para desfazer |
| Funciona sem a vítima fazer nada | Expõe conversa, senha ou imagem |

Quatro respostas possíveis: **corrigir**, **diminuir** (outra barreira), **transferir** (deixar com quem faz melhor, como
o e-mail num provedor) ou **aceitar**, por escrito, com motivo e data para rever. Não responder é aceitar sem saber.

## Por onde começar, num projeto pequeno

Cada item vale mais que todos os de baixo juntos. [prática]

1. Segundo fator, de preferência passkey, em GitHub, e-mail, domínio, nuvem e loja.
2. Expor menos: sem porta de entrada que não precise.
3. Corrigir falha conhecida em dias.
4. Autorização por objeto, com teste.
5. Senha, sessão e segredos do jeito dos capítulos 04 e 08.
6. Atualizador que confere assinatura.
7. Cópia de segurança fora do alcance do servidor, com volta testada.
8. Limites em tudo que recebe pedido.
9. Saber que algo aconteceu.
10. Só então: isolamento fino, criptografia ponta a ponta, programa de recompensas.

## Mitos

| Mito | Verdade |
|---|---|
| "Ninguém atacaria a gente" | Robô não pergunta quem é |
| "É Rust, então é seguro" | Resolve memória; permissão, lógica e dependência continuam ([09](09-rust-e-memoria.md)) |
| "Está atrás da Cloudflare" | Ela não sabe quem pode apagar o canal |
| "Está cifrado" | No caminho, em repouso ou de ponta a ponta? São três coisas |
| "O id é um UUID, ninguém adivinha" | Id vaza em link, log e resposta. Dificulta, não autoriza |
| "Passou no scanner" | Scanner não acha erro de permissão nem de lógica |
| "Só gente de casa usa a rede" | A televisão também usa |
