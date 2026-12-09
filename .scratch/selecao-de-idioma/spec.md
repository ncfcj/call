# Seleção de idioma com pacotes de idioma

Status: needs-triage
Prioridade: baixa (24; nem urgente nem importante) — depois da Fase 6, para não traduzir texto que vai mudar
Depende de: issue 05 de `desktop-ajustes` (a tela de Configurações, onde fica a escolha); melhor
depois da Fase 6 (revisão da UI), para não traduzir textos que ainda vão mudar
Bloqueia: nada

## Objetivo

Os textos do app desktop (menus, botões, itens de configuração, avisos e erros) saem do código e
passam a vir de **pacotes de idioma**. O app vem com dois pré-instalados, **português brasileiro**
(`pt-BR`) e **inglês** (`en`), e a pessoa escolhe o idioma nas Configurações. Um idioma novo é só
um pacote novo, sem mudar o código nem lançar outra versão.

## Escopo inicial

- Um serviço de textos num crate novo, `crates/i18n`: carrega os pacotes, guarda o idioma ativo e
  responde "o texto da chave X, com estes valores". O `desktop` passa a pedir todo texto a ele, por
  chave (`voice-menu-title`, `settings-audio-input`, ...), em vez de escrever a frase no código.
- Os dois pacotes pré-instalados vão **dentro do executável** (`include_str!`): não somem, não
  dependem de arquivo no disco e passam pelo mesmo teste do CI.
- Pacotes extras numa pasta do usuário (ex.: `%APPDATA%\Call\idiomas\<tag>.ftl`), lidos ao abrir
  o app. A lista de idiomas das Configurações mostra os embutidos e os da pasta, cada um pelo nome
  que o próprio pacote declara (ex.: "Español").
- `pt-BR` é o idioma base: toda chave existe nele. Chave que falta noutro pacote cai no `pt-BR`,
  nunca numa tela com a chave crua.
- A escolha fica no `config.txt` (`idioma=en`) e vale na hora, sem reiniciar (a próxima `view` do
  iced já desenha no idioma novo).
- Sem escolha salva: o idioma do Windows, se houver pacote para ele; senão, `pt-BR`.

## Formato do pacote (decidir na triagem)

Recomendado: **[Fluent](https://projectfluent.org/)** (`.ftl`, crate `fluent-bundle`), o formato
da Mozilla. Ele já resolve o que um `chave=valor` simples não resolve:

- variáveis (`Convite: { $codigo }`);
- plural por idioma (`ONLINE — { $n }`, "1 pessoa digitando" / "3 pessoas digitando");
- um arquivo de texto por idioma, fácil de alguém de fora traduzir.

Alternativa mais enxuta: um `chave=valor` lido pelo mesmo parser do `config.txt`
(`desktop/src/settings.rs`), sem dependência nova, com o plural feito à mão nas poucas frases que
precisam. Serve enquanto forem só pt-BR e inglês; vira dívida no terceiro idioma.

## Pontos de atenção

- **Tamanho do trabalho.** Todo `text("...")`, rótulo de botão, tooltip e `notify(...)` do
  `desktop/src` vira uma chave. É mecânico, mas toca quase toda a UI; por isso depois da Fase 6.
- **Erros do servidor.** A API manda `ErrorResponse { code, message }` com a `message` em
  português. O client passa a traduzir pelo `ErrorCode` (que é estável) e só usa a `message` do
  servidor para um código que não conhece. O servidor não muda.
- **Textos que não são da UI.** As mensagens das pessoas, os nomes de servidores e canais não são
  traduzidos. Os textos do instalador e do atualizador (`desktop/src/update.rs`) entram no escopo
  só se forem desenhados pelo app; o do instalador é do empacotador e fica para depois.
- **Datas e horas.** A hora das mensagens segue o formato do idioma (24 h no pt-BR; no inglês,
  decidir). Sem biblioteca de locale pesada: só o que a tela mostra hoje.
- **Layout.** Frase em inglês costuma ter outro tamanho; conferir a barra de canais (240 px), os
  botões de voz e o menu de volume nos dois idiomas.
- **Fonte.** A fonte padrão do iced cobre o alfabeto latino. Um pacote de japonês, chinês, árabe
  ou hebraico precisaria de fonte e, nos dois últimos, de texto da direita para a esquerda: fora
  do escopo, e o app avisa que o pacote não é suportado em vez de mostrar quadrados.
- **Pacote de terceiros.** É só texto, nunca código. O app limita o tamanho do arquivo, ignora um
  pacote com erro de sintaxe (com aviso, caindo no `pt-BR`) e não deixa um pacote da pasta
  substituir os embutidos sem o usuário escolher.
- **Atualização.** O atualizador troca o executável (e com ele os pacotes embutidos), mas não
  mexe na pasta de pacotes do usuário. Pacote extra feito para uma versão antiga continua
  funcionando: as chaves novas caem no `pt-BR`.
- **Chaves estáveis.** Renomear uma chave quebra os pacotes de fora. Chave removida fica
  ignorada; chave renomeada é anotada no changelog.
- **Web congelada.** A web continua só em português.

## Possíveis impossibilidades

Nenhuma. Idiomas que precisam de outra fonte ou de texto da direita para a esquerda ficam fora,
como descrito acima.

## Muda o que já existe

- Os textos do desktop saem do código; em `pt-BR` a tela fica igual à de hoje, palavra por
  palavra.
- As Configurações (issue 05) ganham a seção ou o item **Idioma**.
- O `config.txt` ganha a chave `idioma`.

## Plano de testes

Automatizados:

- `i18n`: cada pacote embutido carrega sem erro; toda chave do `pt-BR` existe no `en` e o
  contrário (o CI quebra se alguém esquecer de traduzir); variáveis e plural formatam certo nos
  dois; chave que falta num pacote cai no `pt-BR`; pacote com erro de sintaxe é recusado; pacote
  grande demais é recusado.
- `desktop`: toda chave usada no código existe no `pt-BR` (ex.: as chaves como constantes, ou um
  teste que monta as telas principais com um pacote que acusa chave desconhecida); `config.txt`
  lê e grava o `idioma`; sem escolha salva, segue o idioma do sistema e cai no `pt-BR`.

Funcional (`scripts/teste-desktop-idioma.ps1`): trocar para inglês nas Configurações e ver login
(depois de sair), chat, chamada, menu de volume e Configurações em inglês, na hora; fechar e abrir:
continua em inglês; voltar para português: igual à de hoje; pôr um pacote de exemplo na pasta e
vê-lo na lista; pôr um pacote quebrado e ver o aviso e o app em `pt-BR`; erro do servidor (ex.:
convite inválido) traduzido.

Regressão: a comum, com atenção a `teste-desktop-tab.ps1`, `teste-desktop-copiar.ps1` e
`teste-desktop-volume.ps1`, que procuram textos na tela: continuam valendo em `pt-BR`.
