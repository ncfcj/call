# 5. Contêineres por dentro

Leia para: decidir o que isolar, limites, contêiner que reinicia, permissão em volume, segurança do
Docker, rede do compose.

## 5.1 O que é um contêiner

Não existe "contêiner" no núcleo. Existe um **processo comum** com três coisas em volta:

| Peça | Responde | Exemplo |
|---|---|---|
| **Namespaces** | O que ele **vê** | PID, rede, montagens, nome da máquina, usuários, IPC |
| **Cgroups** | Quanto ele **usa** | CPU, memória, E/S, número de processos |
| **Capabilities, seccomp, LSM** | O que ele **pode** pedir ao núcleo | Sem `CAP_SYS_ADMIN`, sem `mount` |

Consequências:

- O núcleo é **compartilhado**. Um defeito do núcleo atravessa contêineres. VM tem núcleo próprio e
  isola mais.
- `ps` no hospedeiro mostra os processos do contêiner, com outro PID.
- Contêiner não tem "SO": a imagem traz só arquivos. `uname -r` é o do hospedeiro.
- `nsenter -t PID -n ss -ltnp` usa as ferramentas do hospedeiro dentro da rede do contêiner, sem
  instalar nada na imagem.

No WSL2 há mais uma volta: cada distro também roda em *namespaces* próprios (montagem, PID, UTS) dentro
de **uma única VM**. Distros dividem o núcleo, a rede, o relógio e a memória. [Microsoft: WSL technical
docs, init]

## 5.2 cgroup v2 em três regras

1. Uma árvore só. Processos ficam nas folhas; o grupo que distribui recursos não pode ter processos
   próprios.
2. Três modelos: **peso** (divide o que há), **limite** (teto), **proteção** (piso).
3. O filho nunca ganha mais que o pai.

[kernel: cgroup-v2] Veja a árvore com `systemd-cgls` e o consumo com `systemd-cgtop`. O Ubuntu 26.04
removeu o cgroup v1: confira o que ainda depende dele antes de atualizar. [Ubuntu 26.04, notas]

## 5.3 Compose de produção

```yaml
services:
  app:
    image: exemplo/app:1.4.2        # versão fixa, nunca :latest
    user: "10001:10001"
    init: true
    read_only: true
    tmpfs: [/tmp]
    cap_drop: [ALL]
    security_opt: ["no-new-privileges:true"]
    mem_limit: 512m
    pids_limit: 200
    restart: unless-stopped
    stop_grace_period: 30s
    healthcheck:
      test: ["CMD", "/app", "saude"]
      interval: 10s
      timeout: 3s
      retries: 6
      start_period: 20s
    logging: {driver: json-file, options: {max-size: 10m, max-file: "5"}}
```

É um ponto de partida: aplique um item por vez em serviço que já roda.

- **`restart: unless-stopped`** volta depois do reboot, exceto se você o parou: depois de um
  `docker compose stop`, só volta com `docker compose start` ou `up -d`. `always` volta até nesse caso. A política só vale depois de o contêiner ficar no ar por 10 s.
- **Healthcheck não reinicia nada** no Docker puro. Ele só marca `unhealthy`, e serve ao
  `depends_on` e aos scripts de deploy. Quem reinicia é a saída do processo.
- **Parada:** SIGTERM (ou o `STOPSIGNAL` da imagem), 10 s (ou `stop_grace_period`), SIGKILL. Banco precisa de mais: o PostgreSQL
  ainda faz um *checkpoint*.
- **`/dev/shm` tem 64 MB** por padrão. PostgreSQL com consultas paralelas grandes pode reclamar: use
  `shm_size`.
- **`docker compose down -v` apaga os volumes.** `down` sem `-v` não.

## 5.4 Rede do Docker no hospedeiro

- Cada rede do compose é uma *bridge*, com DNS interno que resolve o **nome do serviço**. Entre
  contêineres não é preciso publicar porta nenhuma.
- `ports: "3000:3000"` escuta em **todas as interfaces**. `"127.0.0.1:3000:3000"` só na própria
  máquina. Escolha sempre de propósito.
- **O Docker passa por cima do `ufw`.** Ele desvia o pacote com DNAT antes da cadeia `INPUT`, onde o
  `ufw` atua. Um `ufw deny 5432` não protege uma porta publicada. Regras suas vão na cadeia
  `DOCKER-USER`, e ali o destino já é o IP **do contêiner**: para a porta original, use
  `conntrack --ctorigdstport`. [Docker: packet filtering, iptables]
- A partir do Docker 28, portas publicadas em `127.0.0.1` deixaram de ser alcançáveis por vizinhos da
  mesma rede. Antes, eram. [Docker: port publishing]
- `network_mode: host` tira a rede isolada e o NAT. Dá menos trabalho por pacote, e perde isolamento.
  Meça antes de trocar.
- O `userland-proxy` (ligado por padrão) atende conexões que o DNAT não pega, como as de `localhost`.
  No WSL espelhado ele tem papel especial: capítulo 9.

## 5.5 Segurança

A regra que resume: **quem fala com o socket do Docker é root do hospedeiro.** Basta montar `/` num
contêiner. Isso vale para:

- todo usuário do grupo `docker`, mesmo sem `sudo`;
- todo contêiner com `/var/run/docker.sock` montado. Montar com `:ro` **não protege**: o `ro` vale para
  o arquivo, e pela API passa qualquer comando;
- todo job de CI num runner que alcança o Docker.

[Docker: security; OWASP Docker Cheat Sheet] Se um painel precisa só ler, ponha um proxy de socket que
libera apenas as rotas de leitura.

Outros pontos:

- Root dentro do contêiner é o UID 0 do hospedeiro, só com menos poderes, a não ser que haja *user
  namespace* ou modo *rootless*.
- `--privileged` tira quase todas as barreiras. Não use para "resolver" permissão.
- **Variável de ambiente não é cofre:** aparece em `docker inspect` e em `/proc/PID/environ`. Arquivo
  com permissão restrita ou `secrets` do compose é melhor.
- Confira que LSM está mesmo ativo (`docker info`, `/sys/kernel/security/lsm`). No WSL2, o AppArmor vem
  compilado mas fica **inativo** no kernel padrão (capítulo 7).

## 5.6 Permissão em volume

O número do UID é o que vale, não o nome. O processo com UID 10001 precisa que a pasta seja do 10001.
Volume **nomeado** vazio herda o dono da pasta da imagem; **bind mount** usa o que já está no
hospedeiro. "Permission denied" em bind mount se resolve com `chown` do número certo, não com `chmod
777`.

## 5.7 Conferência rápida

- [ ] Imagem com versão fixa, e jeito testado de voltar à anterior?
- [ ] Usuário sem root, `cap_drop`, `no-new-privileges`?
- [ ] Teto de memória e de processos?
- [ ] Só as portas necessárias publicadas, e no endereço certo?
- [ ] Rotação de log?
- [ ] Dado importante em volume, com backup lógico?
- [ ] Sei quem alcança o socket do Docker?
