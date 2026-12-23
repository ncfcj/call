# 7. Segurança do servidor

Leia para: permissões, SSH, atualização, segredos, o que o WSL protege e o que não protege.

## 7.1 O modelo de permissão

- Dono, grupo e outros, com leitura (4), escrita (2) e execução (1). Em **diretório**, `x` é permissão
  de atravessar e `w` é de criar e **apagar** nomes. Apagar um arquivo depende do diretório, não do
  arquivo.
- Para abrir `/a/b/c` é preciso `x` em `/`, `/a` e `/a/b`. `namei -l /a/b/c` mostra onde barra.
- `umask 077` antes de criar segredo. Criar e depois `chmod` deixa uma janela aberta.
- **setuid** roda com o dono do arquivo (`sudo` funciona assim). `NoNewPrivileges` o neutraliza.
- **Capabilities** fatiam o poder do root. Dê `CAP_NET_BIND_SERVICE` em vez de root para usar a porta 80.
  `CAP_SYS_ADMIN` é quase root: evite. [man: capabilities(7)]

## 7.2 Ordem de prioridade

Faça de cima para baixo. Cada item vale mais que todos os de baixo juntos.

1. **Expor menos.** Porta que não escuta não é atacada. Prefira túnel de saída a porta aberta.
2. **Atualizar.** `unattended-upgrades` para correções de segurança, com janela de reinício. No WSL, o
   `apt` **não atualiza o núcleo**: ele vem com o WSL (`wsl --update`).
3. **Autenticação forte.** SSH só com chave; 2FA nos painéis; tokens com o menor alcance e com validade.
4. **Menor privilégio.** Um usuário por serviço, sem root, sem grupo `docker`.
5. **Backup testado**, fora do alcance de quem invadir o servidor.
6. **Enxergar.** Logs persistentes, aviso de queda, aviso de disco.
7. Isolamento fino (seccomp, LSM, *rootless*).

## 7.3 SSH

```
# /etc/ssh/sshd_config.d/10-local.conf
PasswordAuthentication no
KbdInteractiveAuthentication no
PermitRootLogin no
AllowUsers SEU_USUARIO
```

- `sshd -t` valida a sintaxe; `sshd -T | grep -i password` mostra o valor **efetivo**. O primeiro valor
  lido vence, e os arquivos de `sshd_config.d/` são lidos em ordem alfabética: um `50-cloud-init.conf`
  pode perder ou ganhar do seu conforme o nome.
- Mantenha uma sessão aberta enquanto testa outra. Erro aqui tranca você do lado de fora.
- Desde o Ubuntu 22.10 o SSH é ativado por **socket**: quem escuta é o `ssh.socket`. Mudou a porta e
  nada aconteceu? Rode `systemctl daemon-reload` e reinicie o `ssh.socket`, ou troque de vez para o
  `ssh.service`. [Ubuntu: sshd socket activation; LP #2069041]
- Trocar a porta reduz ruído de log. Não é proteção.
- Use `~/.ssh` 700 e `authorized_keys` 600. O `sshd` recusa a chave se a pasta pessoal, `~/.ssh` ou o
  arquivo tiver outro dono ou escrita para grupo e outros. O cliente só vê "Permission denied"; o motivo
  aparece em `journalctl -u ssh`.
- O OpenSSH 10 do Ubuntu 26.04 não aceita chaves DSA. Use `ed25519`.

## 7.4 Segredos

- Arquivo fora do repositório, 600, dono igual a quem lê. Pasta 700.
- Nunca em argumento de comando: `ps` mostra a todos. Use entrada padrão ou arquivo.
- Variável de ambiente vaza por `docker inspect`, `/proc/PID/environ` e relatórios de erro.
- Vazou? **Troque** o segredo. Apagar do git não resolve.
- Anote onde cada segredo é usado e quando vence.

## 7.5 Módulos de segurança (LSM)

AppArmor (padrão do Ubuntu) e SELinux restringem um programa mesmo que ele rode como root. Confira o que
está ativo, e não o que está instalado:

```bash
cat /sys/kernel/security/lsm
```

**No kernel padrão do WSL2 o SELinux vem antes do AppArmor na lista, e só um dos dois é ativado.** O
AppArmor fica inativo, mesmo no Ubuntu. [código: config-wsl, séries 6.6 e 6.18] Ou seja: perfis do
Docker e do `snapd` baseados em AppArmor não protegem nada ali. Dá para mudar a ordem com
`kernelCommandLine=lsm=...` no `.wslconfig`, mas afeta todas as distros. Teste antes.

## 7.6 A fronteira do WSL não é uma fronteira de segurança

O WSL foi feito para integrar, não para isolar:

- **Do Windows para o Linux:** qualquer programa do **mesmo usuário do Windows** entra como root com
  `wsl -u root`, sem senha. O `sudo` com senha não protege desse lado.
- **Do Linux para o Windows:** quem entra na distro lê e grava em `/mnt/c` com os direitos do usuário do
  Windows que a iniciou, e pode executar `.exe`.
- Portanto: invadir um contêiner que alcança o socket do Docker leva à distro, e dali aos arquivos do
  usuário do Windows.

Para diminuir isso num servidor, em `/etc/wsl.conf`:

```ini
[interop]
enabled=false
appendWindowsPath=false

[automount]
enabled=false        # quebra tudo que usa /mnt/c e /mnt/d, inclusive backup
```

Isso reduz acidente e o alcance de um usuário comum. Não segura quem já é root na distro, que pode tentar
montar o disco de novo. Se o backup usa `/mnt/d`, monte só o que precisa pelo `/etc/fstab`. A medida mais
forte é outra: usar no
Windows uma conta **dedicada ao servidor**, sem arquivos pessoais.

## 7.7 Runner de CI no servidor

Um runner próprio executa o código do repositório. Com acesso ao Docker, ele manda na máquina. Em
repositório público, nunca rode *pull request* de fora nele; limite à branch principal e exija
aprovação. Dê prioridade baixa de CPU e teto de memória para não derrubar a produção.

## 7.8 Suspeita de invasão

1. Não desligue nem limpe ainda: tire da rede (desligue o túnel ou a porta).
2. Guarde: `ss -tupan`, `ps auxf`, `last -Fa`, `journalctl --since ...`, `docker ps -a`,
   `docker diff NOME`.
3. Troque os segredos **a partir de outra máquina**.
4. Reconstrua do zero a partir do repositório e do backup. Não tente "limpar" um sistema invadido.

## 7.9 Conferência rápida

- [ ] Conheço todas as portas alcançáveis da rede de casa e da internet?
- [ ] SSH sem senha, conferido com `sshd -T`?
- [ ] Correções de segurança entram sozinhas, e o WSL também é atualizado?
- [ ] Sei quem é root de fato (sudo, grupo `docker`, socket, conta do Windows)?
- [ ] Segredos com 600 e um plano para trocar cada um?
