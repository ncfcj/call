# Atualização silenciosa: o Call se atualiza sem abrir o instalador

Status: ready-for-agent
Prioridade: média (8) — a janela do instalador assusta quem atualiza
Depende de: nada. Mexe em `desktop/src/update.rs` e nas telas de atualização em `desktop/src/main.rs`.

## Objetivo

Hoje, quando há versão nova, o app mostra a própria tela ou faixa de atualização. Ao instalar,
**abre também a janela do instalador** com a barra de progresso. Ela aparece por cima de tudo e
parece uma instalação do zero.

Esta spec muda três coisas:

- **Sem janela do instalador:** o app baixa, instala e se reabre sem mostrar o instalador. Quem
  usa vê só o Call: o progresso fica na tela do app e a versão nova abre sozinha.
- **Baixar enquanto usa:** a versão nova é baixada em segundo plano, com o app aberto. A troca
  em si leva poucos segundos.
- **Falha visível:** sem a janela do instalador, um erro dele não aparece em lugar nenhum. O app
  passa a perceber que a atualização não pegou e avisa.

## Por que a janela aparece hoje

`update.rs` configura o `cargo-packager-updater` com `WindowsUpdateInstallMode::Passive`. Esse
modo roda o instalador NSIS com `/P /R`:

- `/P`, o modo passivo, mostra a janela com a barra de progresso e não pede cliques;
- `/R` reabre o app no fim.

O modo `Quiet` roda com `/S /R`: tudo igual, mas sem janela nenhuma. O template NSIS do
`cargo-packager` 0.11.8 (`installer.nsi`, perto da linha 556) reabre o app com `/R` tanto no
modo silencioso quanto no passivo, então o `/R` continua valendo.

A documentação do crate diz que o `Quiet` não pode pedir permissão de administrador. Por isso só
serve para instalação por usuário. **A do Call é por usuário** (`RequestExecutionLevel user`, em
`AppData\Local`), então o caso dele é coberto.

## Escopo inicial

1. **Instalar em silêncio:** trocar `install_mode` para `WindowsUpdateInstallMode::Quiet` em
   `update::check`. É a mudança que resolve o pedido; o resto melhora a experiência em volta.
2. **Baixar antes, instalar depois:** separar `download_and_install()` em duas etapas:
   - `download_extended(...)` baixa em segundo plano assim que a busca acha versão nova, com o
     progresso em bytes (o crate já dá isso, sem dependência nova), e confere a assinatura;
   - `install(bytes)` roda o instalador e encerra o app.
   - Com o download pronto, a faixa do topo diz "Versão X pronta. Reiniciar para atualizar".
3. **Quando trocar:**
   - **na abertura, fora de chamada:** como hoje, instala direto, com a tela do app e o progresso
     do download, e sem a janela do instalador;
   - **com o app em uso:** só quando a pessoa clicar "Reiniciar para atualizar", e nunca no meio
     de uma chamada. Em chamada, o botão fica desabilitado com "depois da chamada";
   - **ao fechar o app:** se o download já estiver pronto, instala na saída, sem perguntar.
     Assim a próxima abertura já vem na versão nova.
4. **Perceber a falha:**
   - antes de rodar o instalador, o app grava `updating=<versão>` no `config.txt`, junto do
     `seen=`;
   - na abertura seguinte, se a versão em uso ainda for a antiga e esse registro existir, o app
     mostra "A atualização para X não terminou". Os botões são "Tentar de novo" e "Instalar
     manualmente": o segundo abre o instalador no modo passivo de hoje, com janela, para a pessoa
     ver o erro;
   - se a versão já for a nova, o registro é apagado e o modal de novidades da versão aparece,
     como hoje.

## Fora do escopo

- **Atualização diferencial (só o que mudou):** o instalador inteiro tem poucos MB, então não
  compensa.
- **Canal beta e escolha de versão.**
- **Desligar a atualização automática** nas Configurações.
- **macOS e Linux:** o app só é distribuído no Windows. Os modos de instalação são opções
  específicas do Windows (`WindowsConfig`).
- **Mudar o instalador NSIS ou o `release.yml`:** não é preciso, porque o mesmo `.exe` aceita
  `/S`.

## Pontos de atenção

- **Antivírus:** um instalador rodando escondido, sem janela, chama mais atenção do antivírus
  (o Kaspersky já atrapalha o build aqui). O instalador é o mesmo e assinado com minisign, mas
  a assinatura minisign não é assinatura de código do Windows. Testar numa máquina com o Kaspersky
  ligado antes de liberar.
- **App que não volta:** se o instalador falhar em silêncio no meio, o app fechou e não reabre.
  O registro `updating=` cobre só a próxima vez que a pessoa abrir o app. Isso é aceitável;
  hoje o risco já existe, só que com janela.
- **Duas cópias abertas:** o instalador fecha o app pelo nome do executável. Com o app fechado
  pelo próprio updater (`exit(0)`), não há conflito. Confirmar que o processo sai antes de o
  instalador tentar sobrescrever o `.exe`.
- **Download pela metade:** se o app fechar no meio do download, nada é instalado. Os bytes
  ficam na memória, e o download recomeça na próxima abertura.
- **Fechar o app instalando:** "instalar ao fechar" deixa a saída alguns segundos mais lenta, sem
  janela. Se isso incomodar, a issue pode ficar só com o botão.
- **Compatibilidade:** quem está na versão atual atualiza para esta com o modo passivo, a última
  vez com janela. Da versão seguinte em diante, a atualização já é silenciosa.

## Plano de testes

- **Unidade:**
  - o registro `updating=` é gravado e lido no `config.txt`;
  - a decisão da abertura sai certa: atualizou (apaga o registro e mostra as novidades), falhou
    (mostra o aviso) ou não havia nada (segue normal).
- **Script `scripts/teste-desktop-atualizacao-silenciosa.ps1`:**
  - usa o `latest.json` local com `CALL_UPDATE_URL`, como o teste de atualização atual;
  - na abertura com versão nova, a tela do app mostra o progresso, **nenhuma janela do instalador
    aparece** e o Call reabre na versão nova com o modal de novidades;
  - com o app aberto, a faixa diz "pronta" depois do download, e o botão reinicia já atualizado;
  - em chamada, o botão espera a chamada acabar;
  - "instalar ao fechar": fechar o app e abrir de novo já vem na versão nova;
  - falha simulada (um `latest.json` com instalador corrompido não passa da assinatura e não
    instala; para a falha do instalador, matar o processo dele): o aviso aparece na abertura
    seguinte.

## Issues

Triagem de 02/12/2026: uma issue só, com a instalação ao fechar. Ver `issues/01`.

A quebra proposta antes da triagem:

1. Modo silencioso e aviso de falha: trocar para `Quiet` e implementar o registro `updating=`.
   Sozinha, já atende ao pedido.
2. Download em segundo plano, com a faixa "pronta", o botão "Reiniciar para atualizar" e a
   instalação ao fechar.
