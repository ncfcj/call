# 4. systemd e logs

Leia para: criar ou corrigir um serviço, tarefa agendada, serviço que não sobe no boot, reinício em
laço, log sumido ou grande demais.

## 4.1 O modelo

O systemd é o PID 1. Ele trabalha com **unidades** (`.service`, `.timer`, `.socket`, `.mount`,
`.target`) e põe cada serviço num cgroup próprio. É por isso que `systemctl stop` acha todos os filhos
e que limites de CPU e memória valem para o serviço todo.

**Onde cada coisa fica**, do mais forte para o mais fraco: `/etc/systemd/system` (seu),
`/run/systemd/system` (gerado, some no boot), `/usr/lib/systemd/system` (do pacote). Nunca edite o
arquivo do pacote: use `systemctl edit NOME`, que cria um complemento em `NOME.d/override.conf`. Veja o
resultado somado com `systemctl cat NOME`. Editou à mão? `systemctl daemon-reload`.

## 4.2 Dependência e ordem são coisas separadas

| Diretiva | Diz | Não diz |
|---|---|---|
| `Wants=` | "Suba aquele também" | Em que ordem; o que fazer se falhar |
| `Requires=` | "Suba aquele; se ele for parado, pare-me" | Em que ordem |
| `After=` | "Se os dois forem subir, espere aquele" | Que aquele deva subir |
| `BindsTo=` | Como `Requires`, e também cai se o outro sumir sozinho | |

Quase sempre você quer o par `Wants=X` + `After=X`. O manual recomenda `Wants` no lugar de `Requires`
para um sistema mais robusto. [man: systemd.unit(5)]

- `After=network.target` não garante rede pronta. Para isso existe `network-online.target`, com
  `Wants` e `After`. Melhor ainda: o programa tentar de novo. No WSL, os serviços de espera
  (`systemd-networkd-wait-online`) são mascarados pelo próprio WSL, porque ele já entrega a rede
  configurada. [código: WSL init.cpp]
- `After=docker.service` garante o Docker, não o contêiner **saudável**. Use `depends_on:
  condition: service_healthy` no compose.

## 4.3 `Type=`: quando o serviço está "pronto"

| Tipo | Pronto quando | Use |
|---|---|---|
| `simple` | O processo foi criado, antes mesmo do `exec` | Evite: um binário inexistente ainda conta como sucesso ao iniciar |
| `exec` | O `execve` deu certo | Padrão bom para programas comuns |
| `notify` | O programa avisa `READY=1` | O melhor, se o programa suporta |
| `oneshot` | O comando terminou | Scripts e tarefas de timer |
| `forking` | O pai saiu | Só para programas antigos |

[man: systemd.service(5)] Um `oneshot` sem `RemainAfterExit=yes` aparece como `inactive (dead)` depois
de rodar bem. Isso é o normal, não uma falha.

## 4.4 Reinício

- O padrão é **não reiniciar**. Para serviço de longa duração: `Restart=on-failure` (ou `always`).
- `RestartSec` padrão é 100 ms. Com o limite padrão de 5 partidas em 10 s, um serviço que quebra na
  hora esgota as tentativas em menos de 1 s e fica em `failed` com `start-limit-hit`. Use
  `RestartSec=5s`, ou `RestartSteps=` com `RestartMaxDelaySec=` para espera crescente (systemd 254+).
- Para sair do bloqueio: `systemctl reset-failed NOME`.
- `WatchdogSec=` mata e reinicia um programa vivo mas travado, se ele mandar `WATCHDOG=1`.
- Parada: SIGTERM, espera `TimeoutStopSec` (90 s por padrão), SIGKILL.
- **Um dono só por processo.** Não junte `restart:` do Docker com uma unidade do systemd que sobe o
  mesmo contêiner. A documentação do Docker avisa que os dois brigam.

## 4.5 Timers no lugar do cron

Vantagens: log próprio, não sobrepõe execuções (o timer não inicia um serviço que ainda está ativo),
dependências, limites e recuperação de execução perdida.

```ini
# exemplo.timer
[Timer]
OnCalendar=*-*-* 04:00
RandomizedDelaySec=15min
Persistent=true

[Install]
WantedBy=timers.target
```

- `Persistent=true` roda no próximo boot o que foi perdido com a máquina desligada. Vale só para
  `OnCalendar`.
- `AccuracySec` tem padrão de **1 minuto**: o systemd junta timers para economizar energia. Precisa de
  hora exata, reduza.
- `OnCalendar` segue o relógio de parede e o fuso. `OnBootSec` e `OnUnitActiveSec` seguem o relógio
  **monotônico**. Num relógio que anda devagar (capítulo 10), "a cada 1 min" dura mais que 1 min.
- Confira antes: `systemd-analyze calendar 'Mon *-*-* 04:00'` e `systemctl list-timers --all`.

## 4.6 Limites e isolamento prontos

```ini
[Service]
MemoryHigh=400M
MemoryMax=512M
CPUWeight=50
TasksMax=200
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
ReadWritePaths=/var/lib/meuapp
```

`systemd-analyze security NOME` dá uma nota de exposição. Aplique uma proteção por vez e teste: o
isolamento usa *namespaces* e seccomp e pode quebrar o programa de um jeito silencioso.
`systemd-run --scope -p MemoryMax=2G comando` põe limite num comando avulso, ótimo para compilações.

## 4.7 journald

| Quero | Comando |
|---|---|
| Log de um serviço ao vivo | `journalctl -u NOME -f` |
| Só erros deste boot | `journalctl -b -p err` |
| O boot anterior (depois de uma queda) | `journalctl -b -1 -e` |
| Mensagens do núcleo | `journalctl -k` |
| Uma janela | `journalctl --since '14:00' --until '14:10'` |
| Espaço usado | `journalctl --disk-usage` |

- **Sobrevive ao boot?** Com `Storage=auto`, só se `/var/log/journal` existir. Sem isso, depois da
  queda não há log do que a causou.
- **Tamanho:** o padrão é 10% do sistema de arquivos, com teto de 4 GB. No WSL, os 10% são de um disco
  virtual de 1 TB, então valem os 4 GB. Ajuste `SystemMaxUse=`.
- **Limite de taxa:** 10.000 mensagens em 30 s por serviço; o excesso é descartado, com um aviso.
  "Sumiu log" num pico pode ser isso.

[man: journald.conf(5)]

### Logs do Docker são outra coisa

O driver `json-file` **não tem rotação por padrão**: um contêiner falante enche o disco. Defina
`max-size` e `max-file` no compose ou no `daemon.json`. Mudar o `daemon.json` só vale para contêineres
criados depois. [Docker: json-file]

## 4.8 Roteiro: "o serviço não sobe"

1. `systemctl status NOME`: estado, código de saída, últimas linhas.
2. `journalctl -u NOME -b --no-pager | tail -50`.
3. Interprete o código: `203/EXEC` é caminho, permissão ou `#!` errado (ou CRLF do Windows);
   `217/USER` é usuário inexistente; `226/NAMESPACE` é proteção apontando para pasta que não existe;
   `status=9/KILL` pede ver OOM.
4. Rode o mesmo comando com o mesmo usuário: `sudo -u USUARIO COMANDO`. Falta de variável de ambiente é
   a causa mais comum: o systemd não lê seu `.bashrc`.
5. `systemd-analyze verify arquivo.service`.

## 4.9 Conferência rápida

- [ ] `Type=exec`, `notify` ou `oneshot`, escolhido de propósito?
- [ ] `Restart=` com `RestartSec` de alguns segundos?
- [ ] Teto de memória e peso de CPU?
- [ ] Roda com usuário próprio, sem root?
- [ ] Timer com `Persistent=true` se perder a hora importa?
- [ ] Log persistente e com teto?
- [ ] Testado com um **reinício de verdade** da máquina, sem login?
