#!/usr/bin/env bash
# Retrato do servidor em alguns segundos. SÓ LEITURA: não muda nada, não instala nada.
#
# Uso:   bash diagnostico.sh            (melhor com sudo, para ver logs e donos de portas)
#        bash diagnostico.sh > retrato.txt
#
# A saída traz nomes de processos, de contêineres e endereços da rede. Leia antes de publicar.
set -u
export LC_ALL=C

titulo() { printf '\n== %s\n' "$1"; }
tem() { command -v "$1" >/dev/null 2>&1; }
alerta() { printf '  [!] %s\n' "$1"; }
# Roda o comando com prazo, para um Docker ou um disco travado não prender o retrato.
com_prazo() { timeout 10 "$@" 2>/dev/null || printf '  (sem resposta ou sem permissão: %s)\n' "$1"; }

titulo "Sistema"
if [ -r /etc/os-release ]; then (. /etc/os-release; echo "  ${PRETTY_NAME:-?}"); fi
echo "  núcleo $(uname -r), $(nproc) CPUs"
uptime
em_wsl=nao
if grep -qi microsoft /proc/sys/kernel/osrelease; then em_wsl=sim; fi
echo "  WSL: $em_wsl"
if [ "$em_wsl" = sim ] && tem wslinfo; then
    echo "  modo de rede: $(timeout 5 wslinfo --networking-mode 2>/dev/null)"
    echo "  versão do WSL: $(timeout 5 wslinfo --wsl-version 2>/dev/null)"
fi

titulo "Pressão (PSI): % do tempo com alguém esperando"
for r in cpu memory io; do
    if [ -r "/proc/pressure/$r" ]; then sed "s/^/  $r /" "/proc/pressure/$r"; fi
done

titulo "CPU e memória"
if tem vmstat; then vmstat 1 3 | sed '3d'; fi
free -m
awk '/^MemTotal/ {t=$2} /^MemAvailable/ {d=$2}
     END {if (t && d/t < 0.10) print "  [!] menos de 10% da memória disponível"}' /proc/meminfo
echo "  maiores processos:"
ps -eo pid,rss,pcpu,comm --sort=-rss | head -6
echo "  processos parados em E/S (estado D):"
ps -eo state,pid,wchan:24,comm | awk '$1 ~ /^D/ {print "  " $0; n++} END {if (!n) print "  nenhum"}'

titulo "Disco"
timeout 10 df -hT -x tmpfs -x devtmpfs -x overlay -x squashfs 2>/dev/null
timeout 10 df -P -x tmpfs -x devtmpfs -x overlay -x squashfs 2>/dev/null |
    awk 'NR>1 && $5+0 >= 80 {print "  [!] " $6 " com " $5 " em uso"}'
timeout 10 df -Pi -x tmpfs -x devtmpfs -x overlay -x squashfs 2>/dev/null |
    awk 'NR>1 && $5+0 >= 80 {print "  [!] " $6 " com " $5 " dos inodes em uso"}'

titulo "Mortes por falta de memória, por grupo"
achou=nao
while IFS= read -r arquivo; do
    mortes=$(awk '$1=="oom_kill" {print $2}' "$arquivo" 2>/dev/null)
    if [ "${mortes:-0}" -gt 0 ]; then
        alerta "$mortes em ${arquivo%/memory.events}"
        achou=sim
    fi
done < <(find /sys/fs/cgroup -name memory.events 2>/dev/null)
if [ "$achou" = nao ]; then echo "  nenhuma registrada (ou cgroup v2 não visível daqui)"; fi

titulo "Serviços"
if tem systemctl && [ -d /run/systemd/system ]; then
    com_prazo systemctl --failed --no-pager --no-legend
    com_prazo systemctl list-timers --all --no-pager
else
    echo "  systemd não está rodando aqui"
fi

titulo "Contêineres"
if tem docker && timeout 10 docker info >/dev/null 2>&1; then
    com_prazo docker ps -a --format 'table {{.Names}}\t{{.Status}}\t{{.Image}}'
    for c in $(timeout 10 docker ps -q); do
        timeout 10 docker inspect -f \
            '{{.Name}} teto_memoria={{.HostConfig.Memory}} reinicios={{.RestartCount}} log={{.HostConfig.LogConfig.Type}} max-size={{index .HostConfig.LogConfig.Config "max-size"}}' \
            "$c" 2>/dev/null
    done | awk '{print "  " $0}
                /teto_memoria=0 / {print "  [!] " $1 " sem teto de memória"}
                /log=json-file max-size=$/ {print "  [!] " $1 " sem rotação de log"}'
else
    echo "  Docker ausente, parado ou sem permissão"
fi

titulo "Rede"
if tem ss; then ss -tulpn; else echo "  sem o comando ss (pacote iproute2)"; fi
awk '/^Udp:/ {
        if (!n) {for (i=2; i<=NF; i++) nome[i]=$i; n=1}
        else for (i=2; i<=NF; i++) if (nome[i] ~ /Errors$/) {
            print "  UDP " nome[i] ": " $i
            if (nome[i]=="RcvbufErrors" && $i>0) print "  [!] fila de socket UDP já encheu desde o boot"
        }}' /proc/net/snmp
for s in rmem_max wmem_max; do
    if [ -r "/proc/sys/net/core/$s" ]; then echo "  net.core.$s = $(cat "/proc/sys/net/core/$s")"; fi
done
if [ -r /proc/sys/net/netfilter/nf_conntrack_count ]; then
    echo "  conntrack: $(cat /proc/sys/net/netfilter/nf_conntrack_count) de $(cat /proc/sys/net/netfilter/nf_conntrack_max)"
fi

titulo "Relógio"
if tem timedatectl && [ -d /run/systemd/system ]; then
    com_prazo timedatectl show -p Timezone -p NTP -p NTPSynchronized
    echo "  timesyncd: $(systemctl is-active systemd-timesyncd 2>/dev/null)  chrony: $(systemctl is-active chrony 2>/dev/null)"
fi
if tem python3; then
    # adjtimex com modes=0 só lê. O campo tick fica depois de freq, status, tolerância e hora.
    python3 -I - <<'PY'
import ctypes, sys
class Timeval(ctypes.Structure):
    _fields_ = [("s", ctypes.c_long), ("us", ctypes.c_long)]
class Timex(ctypes.Structure):
    _fields_ = [("modes", ctypes.c_uint), ("offset", ctypes.c_long), ("freq", ctypes.c_long),
                ("maxerror", ctypes.c_long), ("esterror", ctypes.c_long), ("status", ctypes.c_int),
                ("constant", ctypes.c_long), ("precision", ctypes.c_long), ("tolerance", ctypes.c_long),
                ("time", Timeval), ("tick", ctypes.c_long), ("resto", ctypes.c_char * 256)]
t = Timex()
if ctypes.CDLL(None, use_errno=True).adjtimex(ctypes.byref(t)) < 0:
    print("  adjtimex indisponível"); sys.exit()
ppm = (t.tick - 10000) * 100 + t.freq / 65536
print(f"  tick {t.tick} (normal 10000), ajuste total {ppm:+.1f} ppm")
if abs(ppm) > 1000:
    print(f"  [!] o relógio está sendo empurrado {ppm / 10000:+.2f}%: veja o capítulo 10")
PY
fi

titulo "Segurança"
if [ -r /sys/kernel/security/lsm ]; then
    echo "  LSM ativos: $(cat /sys/kernel/security/lsm)"
else
    echo "  LSM: sem permissão para ler, ou securityfs não montado"
fi
echo "  grupo docker (equivale a root): $(getent group docker | cut -d: -f4)"
if [ -e /var/run/reboot-required ]; then alerta "há atualização esperando reinício"; fi

titulo "Erros recentes"
if tem journalctl && [ -d /run/systemd/system ]; then
    com_prazo journalctl -b -p err -n 20 --no-pager
fi
dmesg 2>/dev/null | grep -iE 'out of memory|oom-kill|i/o error|table full|ext4-fs error' | tail -10
echo
echo "Fim. Nada foi alterado."
