#!/bin/bash
# Testa o confere-commit.sh com um gh de mentira. Roda em qualquer Linux com jq:
# bash scripts/teste-confere-commit.sh
set -uo pipefail

raiz=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export GITHUB_REPOSITORY=dono/repo CALL_ESPERA_CI=2 CALL_INTERVALO_CI=1
falhas=0

# O gh de mentira: cada consulta gasta uma linha de "respostas" (a última se repete) e passa o JSON
# pelo filtro -q, como o de verdade. A linha "erro" é uma consulta que falha.
mkdir "$tmp/bin"
cat >"$tmp/bin/gh" <<'SH'
#!/bin/bash
echo "$2" >>"$PASTA/pedidos"
linha=$(head -1 "$PASTA/respostas")
[[ $(wc -l <"$PASTA/respostas") -gt 1 ]] && sed -i 1d "$PASTA/respostas"
[[ $linha == erro ]] && exit 1
jq -r "$4" <<<"$linha"
SH
chmod +x "$tmp/bin/gh"
export PATH="$tmp/bin:$PATH" PASTA=$tmp

# caso <nome> <código esperado> <trecho da saída> <parte> <respostas...>
caso() {
  local nome=$1 codigo=$2 trecho=$3 parte=$4
  shift 4
  printf '%s\n' "$@" >"$tmp/respostas"
  : >"$tmp/pedidos"
  local saida veio
  saida=$(bash "$raiz/scripts/confere-commit.sh" "$parte" abc123 2>&1)
  veio=$?
  if [[ $veio == "$codigo" && $saida == *"$trecho"* ]]; then
    echo "  ok    $nome"
  else
    echo "  FALHA $nome (código $veio): $saida"
    falhas=$((falhas + 1))
  fi
}
ci() { # ci <id> <status> <conclusão> [app]
  echo "{\"id\":$1,\"status\":\"$2\",\"conclusion\":$3,\"app\":{\"slug\":\"${4:-github-actions}\"}}"
}
lista() { local IFS=,; echo "{\"check_runs\":[$*]}"; }

caso "o último da main" 0 "está na main" main '{"status":"identical"}'
caso "um commit antigo da main" 0 "está na main" main '{"status":"behind"}'
caso "um commit de outra branch" 1 "não está na main (ahead)" main '{"status":"ahead"}'
caso "uma branch que divergiu" 1 "não está na main (diverged)" main '{"status":"diverged"}'
caso "sem resposta sobre a main" 1 "" main erro

passou=$(lista "$(ci 1 completed '"success"')")
caso "CI verde" 0 "passou" ci "$passou"
caso "CI vermelha" 1 "não passou (failure)" ci "$(lista "$(ci 1 completed '"failure"')")"
caso "CI cancelada" 1 "não passou (cancelled)" ci "$(lista "$(ci 1 completed '"cancelled"')")"
caso "espera a CI começar e terminar" 0 "Esperando o ci-ok (sem ci-ok)" ci \
  "$(lista)" "$(lista "$(ci 1 in_progress null)")" "$passou"
caso "uma consulta que falha não derruba" 0 "passou" ci erro "$passou"
caso "desiste no limite" 1 "não terminou" ci "$(lista)"
caso "vale a rodada mais nova" 0 "passou" ci \
  "$(lista "$(ci 2 completed '"success"')" "$(ci 1 completed '"failure"')")"
caso "a mais nova que falhou barra" 1 "não passou" ci \
  "$(lista "$(ci 1 completed '"success"')" "$(ci 2 completed '"failure"')")"
caso "ci-ok de outro app não vale" 1 "não terminou" ci \
  "$(lista "$(ci 1 completed '"success"' outro-app)")"
caso "parte desconhecida" 1 "Parte desconhecida" outra "$passou"

echo
if ((falhas)); then echo "$falhas falha(s)."; exit 1; fi
echo "Tudo certo."
