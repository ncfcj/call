# O CI da main no servidor de casa (runners self-hosted)

O servidor é um Windows 11 com o Call e o Nexus no Ubuntu do WSL. Ele recebe **dois tipos de
runner**, um por sistema, e cada repositório (`ncfcj/call` e `ncfcj/nexus`) registra os seus. No fim
são quatro runners, todos com o rótulo `casa`:

| Runner | Onde | Serve |
| --- | --- | --- |
| `casa-linux-call` | Ubuntu do WSL (serviço do systemd) | CI do Call na main |
| `casa-linux-nexus` | Ubuntu do WSL | CI, Imagem e Deploy do Nexus na main |
| `casa-windows-call` | Windows (serviço do Windows) | Exe de teste na main |
| `casa-windows-nexus` | Windows | job `windows` da CI do Nexus na main |

O GitHub não deixa um runner servir dois repositórios de uma conta pessoal (só de organização),
por isso um por repositório. Eles dividem a máquina: cada um pega um job por vez.

**Só a main vai para casa.** Os workflows escolhem o runner assim: num push, agendamento ou execução
à mão na `main`, com a variável `RUNNER_CASA` valendo `sim`, vai para `casa`; em qualquer outro caso
(PR, outra branch, tag de release), para os runners do GitHub. Sem a variável, tudo continua no
GitHub como antes: os workflows já podem estar na main antes de os runners existirem.

## 1. Antes, uma vez

1. **PRs de fora pedem aprovação** (o Call é público). Em `github.com/ncfcj/call` → Settings →
   Actions → General → "Approval for running fork pull request workflows from contributors" →
   **"Require approval for all external contributors"** → Save. Um PR de fora poderia trocar o
   `runs-on` do workflow para `casa`; com isso, nada dele roda antes de você aprovar. Nunca aprove
   um PR de fora que mexa em `.github/`.
2. **Memória do WSL.** Compilar o Call (com o libwebrtc do app) pede mais que os 6 GB da seção 2.4
   do `deploy/wsl/LEIA.md`. No `%UserProfile%\.wslconfig`, suba o `memory=` para metade da RAM do
   notebook (ex.: `memory=8GB` com 16 GB) e rode `wsl --shutdown` no PowerShell. A tarefa
   "Call - WSL" religa o Ubuntu em até 1 minuto (ou `Start-ScheduledTask -TaskName "Call - WSL"`).
3. **Disco.** Cada runner guarda o código e o `target/` em `_work`: reserve uns 30 GB livres no C:.

## 2. Os runners Linux (no Ubuntu do WSL)

Para cada repositório, abra `github.com/<repo>/settings/actions/runners/new`, escolha **Linux**, e
copie só o valor depois de `--token` (vale 1 hora). No Ubuntu:

```bash
cd ~/call && git pull
deploy/runner/instalar-linux.sh ncfcj/call     # cola o token do Call
deploy/runner/instalar-linux.sh ncfcj/nexus    # cola o token do Nexus
```

O script instala os pacotes que os jobs usam, cria o usuário `gh-runner` (sem sudo, no grupo
`docker`), o Rust dele, baixa o runner em `/opt/actions-runner/<repo>` e o liga como serviço do
systemd com **prioridade baixa** (`Nice=10`, `CPUWeight=20`): o Call e o Nexus no ar têm a CPU
primeiro. Se faltar memória na VM, o Linux mata a compilação antes do banco (`OOMScoreAdjust=500`). O WSL já liga sozinho com o Windows (seção 2.5 do `deploy/wsl/LEIA.md`), e o systemd
sobe os runners com ele.

## 3. Os runners Windows

Mesmo caminho, escolhendo **Windows** na página do GitHub. No PowerShell **(Admin)** do Windows
(troque `<você>` pelo seu usuário do Ubuntu):

```powershell
$s = "\\wsl.localhost\Ubuntu-24.04\home\<você>\call\deploy\runner\instalar-windows.ps1"
powershell -ExecutionPolicy Bypass -File $s -Repo ncfcj/call
powershell -ExecutionPolicy Bypass -File $s -Repo ncfcj/nexus
```

Na primeira vez ele instala pelo `winget` o PowerShell 7, o Git, o NASM, o CMake, o LLVM e o
compilador C++ da Microsoft (Build Tools; demora uns 15 minutos), o Rust em `C:\rust` e o runner
em `C:\actions-runner\<repo>`, como serviço do Windows na conta "Serviço de rede" (sem senha
guardada, sem ser administrador), ligado com o Windows. Os jobs rodam com prioridade abaixo do
normal.

## 4. Ligar

Nos **dois** repositórios: Settings → Secrets and variables → Actions → aba **Variables** →
New repository variable → nome `RUNNER_CASA`, valor `sim`.

Confira em Settings → Actions → Runners: os dois runners do repositório **Idle**. No próximo push
na main, o passo "Set up job" de cada job mostra `Runner name: casa-...`.

## 5. Desligar ou trocar

- **Voltar tudo para o GitHub na hora** (servidor fora do ar, notebook sem bateria): mude
  `RUNNER_CASA` para `nao`. Um job que já estava esperando um runner de casa fica na fila: cancele
  e rode de novo.
- **Ver o log** de um runner Linux: `journalctl -u 'actions.runner.ncfcj-call.*' -n 100`
  (ou `ncfcj-nexus`). No Windows: Serviços → "GitHub Actions Runner (ncfcj-call.casa-windows-call)".
- **Atualizar** o runner: ele se atualiza sozinho. Para atualizar os pacotes ou registrar de novo,
  rode o script outra vez com um token novo.
- **Tirar um runner:** na página Runners do repositório, "Remove", e depois, no Ubuntu,
  `cd /opt/actions-runner/<repo> && sudo ./svc.sh stop && sudo ./svc.sh uninstall` (no Windows,
  `sc.exe delete` no serviço).

## Por que não roda nos PRs

Um runner self-hosted executa o código do job com acesso à rede de casa, ao Docker (que dá root no
WSL) e ao que mais estiver no servidor. Na main só entra o que você mergeou; num PR, entraria o
código de quem abriu. Por isso os PRs (e a release, que sai por tag) ficam nos runners do GitHub.
