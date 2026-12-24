# 15. Registro, incidentes e lei

## Registrar

Sem registro não há como saber o que foi levado, e aí é preciso supor que foi tudo.

| Registre | Nunca registre |
|---|---|
| Login: certo, errado, de onde | Senha, inclusive a **errada** (é quase a certa) |
| Troca de senha, e-mail, fator; sessão encerrada | Token, cookie, código, bilhete, chave |
| Permissão dada e retirada, expulsão, convite | Texto de mensagem, nome de arquivo |
| Recusa 401, 403, 429 | URL completa com parâmetros |
| Ação de administrador e de deploy | E-mail inteiro: use o id |
| Falha ao conferir assinatura | Corpo do pedido |

- Campos estruturados, nunca texto montado: quebra de linha num nome forja registro.
- Hora em UTC, com id do pedido.
- Cópia **fora** da máquina: quem invade apaga o registro local.
- Prazo definido e acesso restrito: registro é dado pessoal.

**Alertar.** Registro que ninguém lê só serve depois. Poucos alarmes, todos com ação: pico de login errado, renovação reusada, erro 5xx,
saída de rede fora do comum, deploy ou release que ninguém fez, administrador novo.

## Responder

O NIST reorganizou o guia em 2025: preparar é contínuo, e o ciclo é detectar, responder, recuperar e melhorar. [norma: N13]

**Uma folha, escrita antes:** quem decide, contatos (hospedagem, domínio, GitHub, loja), como avisar os usuários **sem** usar o
sistema invadido, onde estão as cópias, como trocar cada segredo.

### As primeiras horas

1. **Anote a hora** e tudo que fizer.
2. **Confirme** que é real, sem mexer no que é prova.
3. **Contenha:** tire da rede, sem desligar (a memória some). Feche o caminho de entrada. Desligue o atualizador se há dúvida sobre ele.
4. **Guarde prova:** cópia do disco, registros, estado dos processos e conexões.
5. **Descubra o alcance:** por onde, desde quando, o que alcançava.
6. **Troque os segredos** alcançáveis, de uma máquina limpa. Os que dão acesso a outros, primeiro.
7. **Reconstrua do zero** e volte a cópia anterior à invasão. Limpar servidor invadido não dá garantia.
8. **Avise** quem deve ser avisado.
9. **Análise sem culpado:** o que facilitou, o que teria avisado antes, uma ação com dono e data para cada um.

Trocar segredos (6) antes de conter (3) entrega os novos ao invasor.

| Situação | Primeiro passo |
|---|---|
| Segredo no git público | Trocar agora; depois ver o uso |
| Conta tomada | Encerrar sessões, trocar fator, ver o que fez |
| Dependência maliciosa | [11](11-dependencias.md) |
| Release adulterada | Tirar do ar, avisar por outro canal, versão limpa |
| Vazamento do banco | Conter, medir, avisar; encerrar sessões |
| Ataque de volume | Proxy; não trocar o IP antes de esconder o novo |
| *Ransomware* | Isolar; não pagar como plano; voltar a cópia |

**Avisar os usuários:** o que aconteceu, quando, que dados, o que você fez, o que a pessoa deve fazer. Sem "levamos a sua segurança a
sério" no lugar dos fatos. Se não sabe algo, diga que não sabe.

### Cópia de segurança

3 cópias, 2 meios, 1 fora, **1 que o servidor não consegue apagar**, 0 erro no teste de volta. Cifrada, com a chave em outro lugar. A cópia
tem os mesmos dados do banco: vaza igual, e o prazo de apagar vale para ela.

**Treine** uma vez por ano, com uma hora e uma pergunta: "a chave de assinar vazou; o que fazemos agora?".

## Lei brasileira

Resumo para orientar o projeto; não substitui advogado. Conferido em 24/12/2026.

### LGPD (Lei 13.709/2018)

[lei: B2]

- Vale para tratamento de dado pessoal no Brasil. **Uso particular e sem fim econômico, por pessoa física, fica fora** (art. 4º). Um
  servidor aberto a desconhecidos ou que cobre já pede análise.
- Dado pessoal: tudo que identifica ou pode identificar, inclusive IP e apelido ligado a uma pessoa. Sensível: saúde, religião, opinião
  política, biometria e outros.
- Princípios que viram código: **finalidade** (para que guardo?), **necessidade** (o mínimo), **prazo**, **transparência**, **segurança**.
- Direitos que viram função: ver, corrigir, **apagar**, levar embora.
- Criança e adolescente: há regras próprias. O ECA Digital está na `desenvolvimento-mobile`, comum/05.

### Avisar incidente (Resolução ANPD 15/2024)

[lei: B1, resumo de escritório de advocacia]

| | |
|---|---|
| Quando | Risco ou dano **relevante**. Conta a favor de avisar: dado sensível, de criança, financeiro, **de autenticação**, sob sigilo, ou em larga escala |
| Prazo | **3 dias úteis**, à ANPD e às pessoas; em dobro para agente de pequeno porte |
| Complemento | até 20 dias úteis |
| Guardar o registro | pelo menos 5 anos, **mesmo sem ter avisado** |

### Marco Civil (Lei 12.965/2014)

[lei: B3] Provedor de aplicação **constituído como empresa, profissional e com fim econômico** guarda registros de acesso (data, hora e IP)
por 6 meses, em sigilo (art. 15). Entrega só com ordem judicial.

### Invasão é crime (art. 154-A do Código Penal, Leis 12.737/2012 e 14.155/2021)

[lei: B4] Invadir dispositivo alheio para obter, mudar ou destruir dado sem autorização. Produzir ou distribuir programa **com esse fim** também.
Teste só no que é seu ou com autorização **escrita**, com alvo, período e limites. Curiosidade não é autorização.

Fontes: N13, B1 a B4, L2. Vestígios no servidor: `fundamentos-linux`, 07.
