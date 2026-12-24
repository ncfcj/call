# 3. Armazenamento e durabilidade

Leia para: disco cheio, lentidão de E/S, "perdi dados na queda de luz", backup, banco no WSL, `/mnt/c`
lento, tamanho do `ext4.vhdx`.

## 3.1 As camadas

```
programa → VFS → sistema de arquivos (ext4, overlayfs, 9p) → page cache
        → camada de blocos (fila de E/S) → driver → cache do disco → mídia
```

- **VFS** dá a mesma interface para todos. **Inode** é o arquivo (dono, permissões, blocos). O **nome**
  é só uma entrada num diretório que aponta para o inode.
- Vários nomes podem apontar para o mesmo inode (*hard link*). O arquivo só some quando não há nome
  **nem descritor aberto**.

Daí os dois mistérios clássicos do disco cheio:

| Sintoma | Causa | Prova |
|---|---|---|
| `df` cheio, `du` não acha | Arquivo apagado ainda aberto por um processo | `lsof +L1` |
| "No space left" com espaço livre | Acabaram os inodes | `df -i` |

O ext4 também reserva blocos para o root (5% por padrão no `mkfs`), então um usuário comum vê "cheio"
antes.

## 3.2 O que `write()` garante: quase nada

`write()` copia para o page cache e volta. O dado chega ao disco depois, quando o núcleo decidir.
Só `fsync()` (ou `fdatasync()`) espera o disco confirmar, inclusive esvaziando o cache dele.
[man: fsync(2)] Um programa que grava e não chama `fsync` pode perder os últimos segundos numa queda
de energia. Se só o programa morre, nada se perde: o cache é do núcleo.

O ext4 no modo padrão (`data=ordered`) protege a **estrutura**: grava os dados antes dos metadados e
fecha uma transação a cada 5 s. Você não fica com sistema de arquivos corrompido, mas ainda pode
perder dados recentes. [kernel: admin-guide/ext4]

### Trocar um arquivo sem risco

1. Escreva num temporário **na mesma pasta**.
2. `fsync` no temporário.
3. `rename` por cima do nome final. É atômico: quem lê vê o velho ou o novo, nunca metade.
4. `fsync` no diretório, para o próprio `rename` sobreviver.

[LWN, *Ensuring data reaches disk*] No shell, `mv` na mesma partição é o passo 3. Entre partições
diferentes, `mv` vira cópia e **perde a atomicidade**. Isso vale para o Linux e `/mnt/c`.

### Quando o fsync falha

Depois de um erro, o núcleo pode marcar a página como limpa: chamar `fsync` de novo devolve sucesso
sem o dado estar gravado. Um estudo com ext4, XFS e Btrfs e cinco bancos mostrou que nenhum se protege
totalmente. [Rebello et al., USENIX ATC 2020] A regra: erro de E/S no `dmesg` é incidente grave. Pare,
confira o disco e pense em restaurar do backup, em vez de tentar de novo.

### Vale para bancos

- `fsync=off` no PostgreSQL só serve para banco descartável.
- `synchronous_commit=off` é outra coisa: pode perder os últimos commits, sem corromper.
- Discos de consumo podem mentir sobre o cache. A documentação do PostgreSQL trata disso em
  *Reliability*. Um nobreak vale mais que horas de ajuste.

## 3.3 Desempenho: o que medir

- **Latência** importa mais que banda para banco. `iostat -xz 1`: `r_await` e `w_await` são ms por
  operação; `aqu-sz` é a fila.
- `%util` perto de 100% não quer dizer saturado num SSD, que atende várias operações ao mesmo tempo.
- `fio` mede; `dd` engana, porque mede o page cache. Com `fio`, use `--direct=1` ou `--fsync=1`,
  conforme a pergunta. Nunca aponte o `fio` para um disco com dados.
- `pg_test_fsync` responde direto quantos commits por segundo o caminho aguenta.

## 3.4 overlayfs, a base dos contêineres

A imagem é uma pilha de camadas só de leitura, com uma camada gravável por cima. Alterar um arquivo da
imagem copia o arquivo **inteiro** para cima (*copy-up*). Por isso o Docker manda usar **volumes** para
tudo que grava muito: eles passam por fora do overlay. [Docker: overlayfs-driver]

Sem volume, o dado mora na camada do contêiner e morre com `docker rm` ou `compose up` que o recrie.

## 3.5 No WSL2: dois mundos com custos muito diferentes

| | `/` da distro (ext4) | `/mnt/c`, `/mnt/d` |
|---|---|---|
| Onde está | Dentro do `ext4.vhdx`, um arquivo no NTFS | No NTFS do Windows |
| Caminho | Bloco virtual | Servidor Plan 9 no Windows, cada operação atravessa a VM |
| Use para | Código, banco, volumes, tudo com muitos arquivos | Trocar arquivos e **guardar backup** |
| Permissões e nomes | Linux | Emuladas; sem diferença de maiúsculas por padrão |

A Microsoft recomenda guardar os arquivos do lado de quem os usa. [Microsoft: filesystems] Um banco em
`/mnt/c` é erro: lento e com semântica diferente de trava e sincronização.

### O disco virtual

- Nasce com teto de **1 TB**, mesmo que o disco real seja menor. O `df` dentro do Linux mostra esse teto
  e **não avisa** que o `C:` acabou. Monitore o `C:` pelo Windows ou com `df -h /mnt/c`.
  [Microsoft: disk-space]
- Cresce sozinho e não encolhe sozinho. Apagar 20 GB no Linux não devolve 20 GB ao Windows.
- **`sparseVhd` e `--set-sparse`:** existe um aviso de possível corrupção, e o comando exige
  `--allow-unsafe`. [relato: WSL #13075] Não use em servidor com dados.
- Para encolher com segurança: backup, `wsl --shutdown`, e `diskpart` com `attach vdisk readonly` e
  `compact vdisk`. Um teste de 08/2026 na versão 2.7.3 foi de 21,4 GB para 1,4 GB assim. [relato:
  VRAM Lab] Precisa da janela de manutenção.
- Não mexa no `.vhdx` com ferramentas do Windows, e tire-o do antivírus e da compressão NTFS se der
  problema. Há relatos de falha de escrita com arquivo comprimido ou muito fragmentado. [relato: WSL
  #41134, #42581]
- Montou como somente leitura depois de uma queda: é proteção. Siga o roteiro do `wsl --mount --bare`
  com `e2fsck`. O `remount,rw` não resolve. [Microsoft: disk-space]

## 3.6 Backup

Um backup só existe depois de **restaurado**. O mínimo:

1. **Lógico para o banco** (`pg_dump -Fc`), que é consistente com o banco no ar. Copiar a pasta de dados
   de um banco rodando não é backup.
2. **Fora do que pode falhar junto:** outro arquivo no mesmo `.vhdx` não conta; outro disco conta;
   outro lugar conta mais. A regra 3-2-1: 3 cópias, 2 mídias, 1 fora de casa.
3. **Escrita atômica:** grave como `.parcial`, valide, renomeie.
4. **Validar:** `pg_restore -f /dev/null ARQUIVO`, que lê e descompacta tudo. O `--list` só lê o índice,
   que fica no começo, e **aceita um arquivo cortado**. [teste com PostgreSQL 17] Todo mês, restaurar num
   banco à parte.
   O `pg_dump` não leva usuários nem senhas do servidor: guarde também `pg_dumpall --globals-only`
   (tem senhas em *hash*, trate como segredo) ou um script que recrie os papéis.
5. **Avisar quando não acontece.** Monitore a *ausência* do backup (um *heartbeat*), não só o erro.
6. **Os segredos junto**, num cofre à parte. Sem eles o banco restaurado pode não servir.

`wsl --export` copia a distro inteira e é bom antes de mudança grande, mas exige pará-la para ficar
consistente, e não substitui o `pg_dump`.

Defina os dois números antes de escolher a ferramenta: **RPO**, quanto dado aceito perder, e **RTO**,
quanto tempo aceito ficar fora.

## 3.7 Conferência rápida

- [ ] Banco e volumes no ext4, backup fora do `.vhdx`?
- [ ] Alguém avisa antes de o `C:` encher?
- [ ] Logs com rotação e teto (capítulo 4)?
- [ ] Última restauração de teste há menos de um mês?
- [ ] `dmesg` sem `I/O error`, `EXT4-fs error` ou `Read-only file system`?
