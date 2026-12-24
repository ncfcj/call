# 10. Tempo e relógios

Leia para: token "ainda não válido", TLS recusado, timer fora de hora, fila ou atraso que ninguém
explica, qualquer medida de tempo em VM ou WSL.

## 10.1 Os relógios do Linux

| Relógio | Salta? | A sincronia muda o ritmo? | Conta suspensão? | Use para |
|---|---|---|---|---|
| `REALTIME` | **Sim** | Sim | Sim | Data e hora, validade de token |
| `MONOTONIC` | Não volta | **Sim** | Não | Duração e prazos na mesma máquina |
| `BOOTTIME` | Não volta | Sim | Sim | Prazos que valem com a máquina dormindo |
| `MONOTONIC_RAW` | Não volta | Não | Não | Investigar o próprio relógio |

[man: clock_getres(2); kernel: timekeeping]

Duas confusões caras:

- Medir duração com `REALTIME`: um acerto de hora no meio gera duração negativa ou enorme.
- Achar que `MONOTONIC` é exato. Ele **não volta**, mas anda no ritmo que o disciplinador mandar. Se o
  ritmo estiver errado, todo `sleep`, todo prazo e todo timer "a cada N" saem errados na mesma proporção.

**Nunca subtraia horas de duas máquinas** sem uma estimativa do erro entre elas. Prefira ida e volta,
medida num relógio só.

## 10.2 Como se acerta um relógio

- **Salto (*step*)**: muda de uma vez. Rápido, e quebra quem mede com `REALTIME`.
- **Ajuste gradual (*slew*)**: acelera ou freia até chegar. Suave, e **demora**.

O núcleo oferece dois botões: a **frequência** fina (até ±500 ppm) e o ***tick***, 10.000 µs por padrão,
que aceita de 9.000 a 11.000 no x86 e muda o ritmo em até 10%. [man: adjtimex(2)]

Erro normal de cristal: dezenas de ppm. Cem ppm são cerca de 8,6 s por dia. [conta] Passou de 1.000 ppm
de diferença sustentada, não é cristal: é **alguém ajustando**.

**Um dono só.** `systemd-timesyncd`, `chrony`, `ntpd` e a integração da VM não devem disputar o mesmo
relógio.

```bash
timedatectl                       # sincronizado? qual serviço?
systemctl is-active systemd-timesyncd chrony
adjtimex --print                  # tick, freq, status (pacote adjtimex)
cat /sys/devices/system/clocksource/clocksource0/current_clocksource
```

Sem o pacote, em Python, só leitura: veja `scripts/diagnostico.sh`.

## 10.3 O relógio do WSL2

Há **dois** mecanismos do próprio WSL [código: src/linux/init/main.cpp; drivers/hv/hv_util.c]:

1. Um `chronyd` que o WSL lança **fora da sua distro**. Você não o vê com `systemctl`. Ele segue o
   relógio do Windows por `/dev/ptp0`, salta só nas 3 primeiras medições se o erro passa de 1 s, e depois
   só ajusta aos poucos.
2. Um ajuste do núcleo que dá um salto quando o Linux fica **5 s ou mais atrasado** em relação ao
   Windows. Não age se o Linux estiver **adiantado**.

Junte os dois e aparece a armadilha:

- O `chronyd` corrige aos poucos com até 83.333 ppm, 1/12 do tempo. [man: chrony.conf(5), `maxslewrate`]
- Se o Linux está **adiantado em relação ao Windows** (não à hora certa), ele freia: o *tick* vai a 10.000 × (1 − 1/12) ≈ **9.167**. [conta]
- Corrigir D segundos leva cerca de **12 × D**. Dez minutos de diferença são duas horas com o relógio
  8,3% devagar. [conta]
- Se a referência continua fugindo, ou se outro serviço (como o `timesyncd`) puxa para o lado oposto, a
  correção não termina nunca.

**O *tick* 9.167 é uma assinatura forte:** ele bate com um `chronyd` no freio máximo, que é o que acontece no
WSL quando o Linux está à frente do Windows. A pergunta passa a ser qual dos dois está certo: compare o
Windows com a internet (10.4). A frequência fina completa a conta: *tick* 9.167 com cerca de −33 ppm soma
−83.333. O lado contrário, 10.833, é o acelerador máximo.

### Um caso real

Um servidor de mídia no WSL2 mostrava uma fila de quase 2 s para gente na mesma rede, sem perda. A fila era
a diferença entre a hora de envio e a de chegada. O relógio do servidor andava 8,3% devagar, então a conta
inventava atraso, e o servidor descartava vídeo bom para "aliviar" uma fila que não existia.

O que ficou de lição:

- O número errado era **estável e plausível**. Ninguém suspeita do relógio.
- Achou-se comparando `/proc/uptime` com um relógio **de fora** da VM.
- Parar o `timesyncd` e voltar o *tick* na mão não durou: o valor voltou sozinho, o que aponta para o
  `chronyd` do WSL. Sintoma tratado, causa viva. O que criou a diferença
  ainda não estava confirmado quando isto foi escrito.
- O programa também mudou: decisão que corta serviço não depende mais de um relógio só.

## 10.4 Medir o ritmo

Só leitura, **a partir de outra máquina**, por 60 s ou mais:

```powershell
ssh SERVIDOR "for i in 1 2 3 4 5 6 7; do cat /proc/uptime; sleep 10; done" |
  ForEach-Object { "$(Get-Date -Format HH:mm:ss.fff)  $_" }
```

Compare quanto andou cada coluna. Diferença abaixo de 0,1% é normal nesse método, que inclui a variação
da rede. `date` e `sleep` dentro da mesma VM **não provam nada**: os dois usam o relógio suspeito.

Depois, a **diferença** entre os dois sistemas, no PowerShell do servidor. O ritmo diz que há correção; a
diferença diz se ela está terminando:

```powershell
1..3 | ForEach-Object {
  $l = [double]::Parse((wsl -d DISTRO -- date +%s.%N), [cultureinfo]::InvariantCulture)
  $w = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() / 1000
  'Linux - Windows = {0:N2} s' -f ($l - $w); Start-Sleep 60
}
```

- Positiva e caindo perto de 5 s por minuto: o `chronyd` está pagando a diferença. Faltam uns 12 × ela.
- Positiva e parada: algo a recria, como outro serviço de hora, inclusive em **outra distro**.
- Perto de zero com o *tick* em 9.167: esta explicação não serve. Procure outra.

Por fim, o Windows contra o mundo:

```powershell
w32tm /query /status /verbose
w32tm /stripchart /computer:time.windows.com /samples:5 /dataonly
```

## 10.5 Corrigir, nesta ordem

Cada passo muda o servidor: peça o ok do dono e meça de novo depois de cada um.

1. **Acertar o Windows**, que é a referência: serviço `w32time` ligado e automático, `w32tm /resync`. Só siga
   com o erro abaixo de 1 s, ou o WSL copiará a hora errada.
2. **Tirar o disputante no Linux:** no Ubuntu 24.04 e anteriores, `sudo systemctl disable --now
   systemd-timesyncd`. A Canonical recomenda isso no WSL. [Ubuntu: WSL time sync] Faça
   em toda distro ligada, e não use `timedatectl set-ntp true`, que o religa. Sozinho, este passo nem sempre
   basta. [relato: WSL #12583] Desfazer: `sudo systemctl enable --now systemd-timesyncd`.
3. **Recomeçar a sincronia:** `wsl --shutdown` em janela combinada, pelo roteiro de reinício limpo (8.6). O `chronyd` volta a poder saltar nas
   primeiras medições, em vez de levar 12 × D.
4. **Atualizar o WSL.** A 3.1.0, em prévia em dezembro de 2026, mascara o `timesyncd` sozinha.

Forçar `adjtimex --tick 10000` não corrige: o `chronyd` reescreve o valor. Serve só para confirmar quem manda.
Voltou depois de tudo isso? Rastreie quem chama `clock_adjtime` (`perf trace` ou `bpftrace`).

`timedatectl` dizendo "synchronized: yes" **não** garante ritmo certo.

## 10.6 No seu programa

- Duração: relógio monotônico. Em Rust, `Instant`; data, `SystemTime`.
- Token e TLS: tolere de 30 a 60 s de diferença, e registre a hora dos dois lados na recusa.
- Registre hora em UTC, com milissegundos.
- Alarme barato: compare o relógio monotônico com o de um cliente ou serviço externo por alguns minutos.
  Ritmo fora de ±1% merece aviso.

## 10.7 Conferência rápida

- [ ] Um único serviço acerta o relógio?
- [ ] O ritmo foi medido contra um relógio de fora?
- [ ] O *tick* está em 10.000?
- [ ] O Windows está certo em relação à internet?
- [ ] Alguma decisão do programa depende de subtrair horas de máquinas diferentes?
