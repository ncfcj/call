# 13. Fontes

Leia para: conferir uma afirmação, aprofundar, ou decidir em qual fonte acreditar.
Consultadas em 23/12/2026.

## 13.1 Quanto vale cada fonte

1. **Medição no seu servidor**, com método descrito. Vence as outras para o seu caso.
2. **Código-fonte** da versão que está rodando.
3. **Documentação oficial** da versão que está rodando.
4. **Livro ou artigo revisado.** Ótimo para o porquê; o detalhe pode ter envelhecido.
5. **Relato** (issue, fórum, blog). Bom para hipótese, fraco como prova.

Antes de citar um padrão ou limite, confira a **versão**: muita resposta certa para 2018 está errada hoje.

## 13.2 Livros

| Livro | Serve para |
|---|---|
| Ward, *How Linux Works*, 3ª ed., No Starch, 2021 | O melhor começo: do boot à rede, sem pressupor muito |
| Arpaci-Dusseau, *Operating Systems: Three Easy Pieces* ([grátis](https://pages.cs.wisc.edu/~remzi/OSTEP/)) | A teoria: processos, memória, concorrência, discos |
| Kerrisk, *The Linux Programming Interface*, No Starch, 2010 | Chamadas de sistema em profundidade. Anterior ao cgroup v2 |
| Nemeth, Snyder, Hein, Whaley, Mackin, *UNIX and Linux System Administration Handbook*, 5ª ed., 2017 | Administração no dia a dia |
| Gregg, *Systems Performance*, 2ª ed., 2020 | Método e ferramentas de desempenho |
| Gregg, *BPF Performance Tools*, 2019 | Observar o núcleo em produção |
| Rice, *Container Security*, 2ª ed., O'Reilly | O que isola um contêiner e o que não isola |
| Love, *Linux Kernel Development*, 3ª ed., 2010 | Conceitos do núcleo. O escalonador descrito já mudou |
| Billimoria, *Linux Kernel Programming*, 2ª ed., Packt | O núcleo com versões recentes |
| Beyer e outros, *Site Reliability Engineering* ([grátis](https://sre.google/books/)) | Alarme, incidente, disponibilidade |

Ordem sugerida: Ward, OSTEP, Gregg. Os outros são de consulta.

## 13.3 Artigos

- Rebello e outros, [*Can Applications Recover from fsync Failures?*](https://www.usenix.org/conference/atc20/presentation/rebello), USENIX ATC 2020.
- Gregg, [*Linux Load Averages: Solving the Mystery*](https://www.brendangregg.com/blog/2017-08-08/linux-load-averages.html), 2017.
- Gregg, [*USE Method: Linux Performance Checklist*](https://www.brendangregg.com/USEmethod/use-linux.html).
- Down, [*In defence of swap*](https://chrisdown.name/2018/01/02/in-defence-of-swap.html), 2018.
- [*Ensuring data reaches disk*](https://lwn.net/Articles/457667/), LWN, 2011.

## 13.4 Núcleo e manuais

- [cgroup v2](https://docs.kernel.org/admin-guide/cgroup-v2.html), [PSI](https://docs.kernel.org/accounting/psi.html),
  [EEVDF](https://docs.kernel.org/scheduler/sched-eevdf.html), [limite de CPU](https://docs.kernel.org/scheduler/sched-bwc.html)
- [sysctl vm](https://docs.kernel.org/admin-guide/sysctl/vm.html), [sysctl net](https://docs.kernel.org/admin-guide/sysctl/net.html),
  [ip-sysctl](https://docs.kernel.org/networking/ip-sysctl.html), [overcommit](https://docs.kernel.org/mm/overcommit-accounting.html)
- [ext4](https://docs.kernel.org/admin-guide/ext4.html), [overlayfs](https://docs.kernel.org/filesystems/overlayfs.html),
  [relógios](https://docs.kernel.org/core-api/timekeeping.html)
- [Páginas de manual](https://man7.org/linux/man-pages/): `signal(7)`, `socket(7)`, `udp(7)`, `capabilities(7)`,
  `namespaces(7)`, `cgroups(7)`, `fsync(2)`, `adjtimex(2)`, `clock_getres(2)`
- [systemd](https://www.freedesktop.org/software/systemd/man/latest/): `systemd.unit`, `systemd.service`, `systemd.exec`,
  `systemd.resource-control`, `systemd.timer`, `journald.conf`
- [chrony.conf](https://manpages.debian.org/chrony.conf.5)

## 13.5 Docker, banco e segurança

- Docker: [segurança](https://docs.docker.com/engine/security/), [limites](https://docs.docker.com/engine/containers/resource_constraints/),
  [firewall](https://docs.docker.com/engine/network/packet-filtering-firewalls/),
  [portas](https://docs.docker.com/engine/network/port-publishing/),
  [json-file](https://docs.docker.com/engine/logging/drivers/json-file/),
  [início automático](https://docs.docker.com/engine/containers/start-containers-automatically/)
- [OWASP Docker Security Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Docker_Security_Cheat_Sheet.html)
- [PostgreSQL: confiabilidade e WAL](https://www.postgresql.org/docs/18/wal-reliability.html)
- [Ubuntu 26.04, resumo para quem vem da LTS](https://documentation.ubuntu.com/release-notes/26.04/summary-for-lts-users/)

## 13.6 WSL

- Microsoft: [configuração](https://learn.microsoft.com/en-us/windows/wsl/wsl-config),
  [rede](https://learn.microsoft.com/en-us/windows/wsl/networking), [systemd](https://learn.microsoft.com/en-us/windows/wsl/systemd),
  [disco](https://learn.microsoft.com/en-us/windows/wsl/disk-space), [arquivos](https://learn.microsoft.com/en-us/windows/wsl/filesystems),
  [problemas](https://learn.microsoft.com/en-us/windows/wsl/troubleshooting), [perguntas](https://learn.microsoft.com/en-us/windows/wsl/faq)
- [Firewall do Hyper-V](https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/hyper-v-firewall)
- Código: [microsoft/WSL](https://github.com/microsoft/WSL) (documentação técnica em `doc/docs/technical-documentation`; a partida em
  `src/linux/init/main.cpp`) e [WSL2-Linux-Kernel](https://github.com/microsoft/WSL2-Linux-Kernel) (`arch/x86/configs/config-wsl`)
- [Ubuntu no WSL: sincronia de hora](https://ubuntu.com/wsl/docs/stable/explanation/time-sync/)
- Relatos: microsoft/WSL [#9231](https://github.com/microsoft/WSL/issues/9231) (sessão 0),
  [#12583](https://github.com/microsoft/WSL/issues/12583) e [#42426](https://github.com/microsoft/WSL/issues/42426) (relógio);
  moby [#48075](https://github.com/moby/moby/issues/48075) e [#48514](https://github.com/moby/moby/issues/48514) (portas)

## 13.7 O que envelhece primeiro

Reconfira antes de usar: versões e padrões do WSL, `rmem_max` por versão do núcleo, comportamento de portas do
Docker, estado das issues, suporte do Ubuntu. Os conceitos dos capítulos 1 a 3 mudam devagar.
