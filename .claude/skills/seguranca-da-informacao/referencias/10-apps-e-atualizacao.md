# 10. Apps instalados, atualização e controle remoto

O app roda no PC da pessoa, com os poderes dela. O invasor pode ler, alterar e depurar o **seu** programa no PC **dele**.

## O app não guarda segredo seu

Tudo que está no executável é público: chave de API, senha, regra. O servidor não pode confiar no cliente, nem no seu: qualquer
um escreve outro cliente. Limite, permissão e preço se decidem no servidor.

O que o app guarda é o segredo **da pessoa**: Cofre de Credenciais ou DPAPI no Windows, Keystore no Android, Keychain na Apple.
Isso protege de outro usuário e de disco copiado, **não** de um programa rodando como a mesma pessoa.

## Fronteiras do Windows

A Microsoft publica o que trata como fronteira de segurança. [norma: N15]

| É fronteira | **Não** é fronteira |
|---|---|
| Processos, usuários e sessões diferentes | UAC: é defesa em profundidade |
| Rede e máquina | Administrador para o núcleo |
| Máquina virtual | |

O que isso muda: um programa malicioso rodando na conta da pessoa tem caminhos conhecidos para subir. Pedir elevação continua
certo, desde que por pouco tempo e para uma tarefa só.

## Rodar o mínimo como administrador

1. O app principal roda **sem** elevação. Um processo auxiliar pequeno faz só o que precisa.
2. Executável elevado mora numa pasta que o usuário comum não grava (`Program Files`) e tem assinatura (Authenticode). O que se
   eleva e pode ser trocado por outro programa é uma escada pronta.
3. O auxiliar aceita só comandos do protocolo, com valores conferidos. **Nunca** "rode este programa" ou "grave neste caminho".
4. Encerra junto com o app e após um prazo parado.

**Canal entre os processos** (*named pipe*):

- Nome aleatório; `FILE_FLAG_FIRST_PIPE_INSTANCE`, para ninguém ter criado antes; `PIPE_REJECT_REMOTE_CLIENTS`.
- Permissão só para o usuário atual.
- **Os dois lados** conferem quem está do outro (PID e caminho do executável). PID se reusa: segure o *handle* do processo.
- Toda mensagem é dado de fora: tamanho, tipo, faixa.
- Porta em `127.0.0.1` é pior: qualquer programa e **qualquer site aberto** alcança. Se precisar, exija segredo por sessão e
  confira `Origin` e `Host`.

## DLL plantada

O Windows procura a biblioteca primeiro na pasta do executável. Um instalador rodando em *Downloads* carrega uma `version.dll`
deixada ali.

- `SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)` no começo, e caminho completo ao carregar.
- Ligação `/DEPENDENTLOADFLAG:0x800` para as que carregam antes do `main`.
- Instalador que extrai em pasta temporária: nome aleatório, criada por ele, permissão restrita.
- Caminho de serviço ou tarefa **entre aspas**.

## Links que abrem o app

`call://...` vem de qualquer página. Interprete para uma lista fechada de ações, nunca passe o texto adiante, e peça confirmação
antes de entrar, enviar ou mudar algo.

## Atualizador

É a função mais poderosa do app: roda código novo em todas as máquinas. O Notepad++ mostrou o risco em 2025: invadiram a
**hospedagem**, desviaram o pedido de atualização de alvos escolhidos, e o app não conferia a autenticidade. [incidente: I5]

| Ataque | Defesa |
|---|---|
| Servidor ou conta de publicação invadida | **Assinatura** conferida com chave pública dentro do app |
| Troca no caminho | TLS **e** assinatura |
| Volta para versão furada | Recusar versão menor ou igual; assinar também versão, sistema e nome do arquivo |
| Congelar numa versão velha | Data de validade no manifesto assinado; avisar se faz tempo sem conferir |
| Arquivo trocado entre conferir e rodar | Baixar em pasta própria, manter o arquivo aberto sem escrita compartilhada, conferir e rodar o mesmo arquivo |
| Chave roubada | Chave fora da máquina que compila; plano de troca |

- **Hash ao lado do arquivo não é assinatura.** Quem troca um troca o outro.
- Assine só **depois** de a CI passar, num trabalho que não executa código de terceiros.
- **Troca de chave:** embarque já a chave de reserva, ou publique uma versão, assinada pela velha, que traz a nova. Sem isso, chave
  perdida é reinstalação à mão para todo mundo.
- **Chave vazada:** pare de publicar, avise por outro caminho, solte a versão com a chave nova. A AnyDesk precisou revogar
  certificados e trocar senhas em 2024, depois de invadirem a produção. [incidente: I6]
- Assinatura própria (minisign) protege a atualização; Authenticode protege a **primeira** instalação e dá nome ao editor. São
  complementares.
- O modelo completo, com papéis e validades, é o TUF (`theupdateframework.io`). Leia antes de inventar.

## Controle remoto

É a mesma capacidade de um programa espião, com consentimento. A diferença está em **mostrar e deixar cortar**.

- Pedido explícito, por pessoa, a cada vez. Nada de "sempre permitir" escondido.
- A decisão é conferida **no computador controlado**, a cada comando, contra a identidade que a mídia autenticou, não contra um id
  escrito na mensagem.
- Aviso visível o tempo todo, com o nome, e atalho que corta sem depender de quem controla.
- O controle não alcança as próprias janelas de permissão, nem o aviso.
- Teclas e botões soltos quando termina, por qualquer caminho, inclusive queda e travamento.
- Área de transferência e arquivos são permissões **separadas**.
- Limite de eventos por segundo e valores conferidos.
- Registro local de quem controlou e quando.

**O golpe.** O criminoso liga como "suporte do banco" e pede para instalar um programa de acesso remoto **legítimo**. Não há falha
técnica. O que ajuda: texto que diz a consequência ("Fulano vai poder clicar e digitar no seu PC"), destaque quando a pessoa é
recém-chegada ou não tem amigos em comum, e um aviso de que o Call não faz suporte por acesso remoto.

## Conteúdo dos outros

- Mensagem, nome, imagem, áudio, vídeo e arquivo vêm de estranhos: limites do [06](06-entradas-e-injecao.md) valem no cliente.
- Nunca abra sozinho um arquivo recebido. Salve com a marca da internet e o nome limpo.
- Link: mostre o domínio real; confirme quando o texto e o destino são diferentes.
- Notificação com texto de mensagem aparece na tela bloqueada e na transmissão. Dê a opção de esconder.
- Captura de tela: escolher uma janela vaza menos que o monitor inteiro.

## ClickFix e parentes

A página ou a pessoa pede para **colar um comando** no Executar ou no Terminal, ou instalar um "conserto" para o som da reunião. Em
2026 um falso erro do Teams, numa reunião montada para isso, entregou a conta que publicava o `axios`. [incidente: I3]

Regra do produto: o app **nunca** pede para colar comando. Regra de quem mantém: nada instalado durante uma chamada com
desconhecido.

## Defesas do compilador

O Rust para Windows já liga ASLR e DEP. Control Flow Guard (`-C control-flow-guard`) e pilha de sombra (`/CETCOMPAT`) são camadas
baratas, úteis se há C ou C++ junto; teste com os drivers de vídeo antes.

Fontes: N15, I3, I5, I6, L2. Celular: `desenvolvimento-mobile`.
