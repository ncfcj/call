# 12. Guia de decisões

Leia para: escolher entre opções. Cada seção diz o critério, a recomendação padrão e o que a mudaria.
Preencha com a medição do servidor antes de recomendar.

## 12.1 Como decidir

1. Qual **problema medido** a mudança resolve? Sem problema, a resposta padrão é não mexer.
2. O que acontece se der errado, e **como se volta atrás**?
3. O que passa a exigir manutenção? Cada peça nova é uma peça que quebra.
4. Dá para testar pequeno antes?

| Reversível? | Impacto | Faça |
|---|---|---|
| Sim | Baixo | Mude e meça |
| Sim | Alto | Janela combinada, volta ensaiada |
| Não | Qualquer | Backup **restaurado em teste**, ok explícito do dono |

## 12.2 Onde hospedar

| Opção | Escolha quando | Preço que se paga |
|---|---|---|
| **WSL2** | O PC precisa continuar sendo Windows; carga pequena; queda curta é aceitável | Dois sistemas para manter; relógio, rede e ciclo de vida presos ao Windows |
| **VM no Hyper-V** (Windows Pro) | Precisa do Windows, mas quer um Linux independente, com núcleo do Ubuntu e início automático | Memória reservada; rede *bridge* a configurar |
| **Linux direto na máquina** | A máquina é só servidor | Reinstalar e migrar |
| **VPS** | Precisa de IP público, energia e internet de centro de dados | Mensalidade; dados fora de casa; recursos menores |

**Padrão:** máquina dedicada pede Linux direto. É o que remove mais causas de falha de uma vez: ociosidade,
dois firewalls, `chronyd` escondido, Windows Update. Máquina compartilhada com uso de Windows fica no WSL2
ou no Hyper-V.

**Sinais de que passou da hora de sair do WSL2:** defeito medido que nasce na camada do WSL ou do Windows e
volta depois de corrigido; segunda queda causada por eles; horas
gastas com relógio ou rede da VM; necessidade de AppArmor ou de um núcleo específico; compromisso de
disponibilidade com outras pessoas.

**Migração segura:** instalar em **outro disco** ou máquina (no mesmo disco, a instalação apaga o Windows, o
banco e os backups que estiverem nele); restaurar backup lógico; subir o mesmo compose; testar por alguns dias;
parar o antigo, levar o último backup e virar; manter o antigo desligado e intacto por um tempo.

O que muda ao sair do Windows, e costuma ser esquecido:

- **O firewall.** Os do Windows barravam a entrada. No Linux puro, o Docker abre as portas publicadas por cima do
  `ufw`: prenda painéis a `127.0.0.1` **antes** da troca, e confira também o IPv6.
- **Caminhos `/mnt/c` e `/mnt/d`** em scripts de backup. Sem um segundo disco montado ali, a cópia cairia no
  mesmo disco do banco.
- **O que só roda no Windows**, como runners de compilação.
- **Túnel ligado nos dois lados** divide o tráfego entre o servidor velho e o novo.
- **Voltar atrás perde o que foi escrito depois da virada**, a menos que você leve um backup de volta.

**Notebook como servidor:** ignore a tampa (`HandleLidSwitch=ignore` em `/etc/systemd/logind.conf.d/`), mascare
`sleep.target` e `suspend.target`, ligue na BIOS a volta automática depois da falta de energia, se houver, e
limite a carga da bateria. Teste rede e vídeo com um pendrive antes de instalar.

## 12.3 Contêiner ou serviço do systemd

- **Contêiner**: aplicação com dependências próprias, que muda sempre e precisa voltar à versão anterior.
- **systemd**: tarefa da própria máquina (backup, deploy, limpeza), ou programa único em binário estático.
- Não misture os dois donos no mesmo processo.
- **Kubernetes** para um servidor só: não, salvo para aprender. O compose resolve com muito menos peças.

## 12.4 Banco em contêiner ou não

Contêiner serve bem, com: volume nomeado em ext4 (nunca `/mnt/c`), versão principal fixa, `shm_size` se
precisar, `stop_grace_period` longo, teto de memória com folga (contando o `shared_buffers`), backup lógico
fora da máquina. O overlayfs não participa, porque os dados ficam no volume.

**Não desligue `fsync`.** Se a lentidão é a espera do disco e perder os últimos instantes for aceitável, o
botão certo é `synchronous_commit=off`: pode perder transações recentes numa queda, sem corromper o banco.
[PostgreSQL: WAL]

## 12.5 Limites de memória

Padrão: todo contêiner com teto, pelo pico medido mais 50%, e a soma cabendo na RAM. A reserva
(`mem_reservation`) só protege com reserva também nos grupos de cima (2.4). Tarefas pesadas (compilação, CI) com o teto **mais apertado**, para que a vítima seja sempre a que pode morrer. Sem
teto em nenhum lugar, quem escolhe a vítima é o OOM killer, e ele costuma escolher o maior: o banco.

## 12.6 Backup

Comece por duas perguntas: quanto dado posso perder (**RPO**) e quanto tempo posso ficar fora (**RTO**).

| RPO aceitável | Método |
|---|---|
| 1 dia | `pg_dump` diário para outro disco **e** outro lugar |
| 1 hora | `pg_dump` mais frequente, se o banco é pequeno |
| Minutos | Arquivamento contínuo de WAL (pgBackRest, WAL-G) |

Regra 3-2-1: três cópias, dois meios, uma fora de casa. Um disco no mesmo gabinete não protege de roubo,
raio nem de *ransomware*. Escreva em arquivo temporário e renomeie no fim, para nunca confundir cópia pela
metade com cópia boa. **Backup que nunca foi restaurado é só esperança**: ensaie todo mês e anote o
tempo.

## 12.7 Atualizar ou esperar

- Correção de **segurança** do que está exposto: em dias.
- Versão de **manutenção**: mensal, em janela.
- Versão **nova do Ubuntu**: a 24.04 tem suporte padrão até 2029, então não há pressa. Antes da 26.04,
  confira: cgroup v1 removido, `chrony` no lugar do `timesyncd`, `sudo` e utilitários básicos reescritos em
  Rust, `apt-key` ausente, `/tmp` em memória, OpenSSH sem DSA. [Ubuntu 26.04, notas] Em WSL, prefira
  **importar uma distro nova ao lado** e migrar, em vez de atualizar no lugar.
- **WSL**: leia as notas; evite a prévia em servidor, salvo se ela corrige um defeito que você tem.
- PostgreSQL de versão principal: exige `pg_upgrade` ou exportar e importar. Trocar só a etiqueta da imagem
  faz o contêiner recusar os dados.

## 12.8 Expor um serviço

Ordem de preferência: não expor; VPN; túnel de saída; porta aberta. Porta aberta só quando o protocolo
exige (mídia UDP), uma porta, um programa mantido, e com medição de abuso.

## 12.9 Ajustar o núcleo

Só com contador que prova o limite (capítulo 6.7). O único ajuste de rede que costuma se pagar num servidor
pequeno de mídia é o teto do buffer UDP, em núcleo anterior ao 6.18. Trocar algoritmo de congestionamento
do TCP não muda nada em mídia UDP.

## 12.10 Monitorar

Mínimo que vale o trabalho, nesta ordem:

1. Alguém **de fora** pergunta se o serviço vive (o servidor não avisa que morreu).
2. O backup avisa quando **termina**; a falta do aviso é o alarme.
3. Disco acima de 80%, no Linux e no Windows.
4. OOM, reinício de contêiner e unidade em `failed`.
5. PSI de memória e de E/S.
6. Ritmo do relógio, se for VM.

Alarme que ninguém atende é ruído: cada um precisa de uma ação escrita.

## 12.11 Modelo de resposta

> **Recomendo** X.
> **Porque** (medição ou fonte).
> **Mudaria de ideia se** (condição).
> **Risco** e **como desfazer**.
> **Próximo passo**: comando de leitura ou de mudança, dito claramente qual dos dois.
