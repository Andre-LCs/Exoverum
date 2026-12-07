#!/bin/bash
# Compara os logs gerados (em $OUT/logs) com os de experiments/reference.
# Uso: experiments/compare.sh [id ...]
#   sem argumentos: compara todos os ids de referencia que tenham log gerado;
#   com argumentos: um id sem log gerado conta como falha.
# Normalizacao: remove codigos de terminal e CR; mantem so as linhas [exp] e os
# marcadores de desfecho ([kernel] hello, domain abort, ring-3 fault, ring 3 exit,
# pct_*, cap_grant, revoke*, [boot] error). Ignora o que varia de maquina para
# maquina: frames_before/frames_after (mapa de memoria do firmware) e, nos cenarios
# sc_*/scen_*, o registrador r6 (medida de tempo). Confere ainda que o numero de
# frames consumidos (frames_before - frames_after) seja o mesmo.
cd "$(dirname "$0")/.."
OUT=${OUT:-experiments/out}
REF=experiments/reference

norm() { # $1=arquivo $2=id
  tr -d '\033\r' < "$1" \
    | grep -a '^\[exp\]\|^\[kernel\] \(hello\|domain abort\|ring-3 fault\|ring 3 exit\|pct_\|cap_grant\|revoke\|EXCEPTION\)\|^\[boot\] error' \
    | grep -av '^\[exp\] frames_' \
    | case $2 in sc_*|scen_*) grep -av '^\[exp\] r6 ';; *) cat;; esac
}
delta() { # $1=arquivo -> frames consumidos (ou vazio)
  tr -d '\033\r' < "$1" | awk '/^\[exp\] frames_before/{b=$3} /^\[exp\] frames_after/{a=$3} END{if(b!=""&&a!="")print b-a}'
}

if [ $# -gt 0 ]; then IDS="$*"; STRICT=1
else IDS=$(for f in $REF/*.log; do id=$(basename $f .log); [ -f "$OUT/logs/$id.serial" ] && echo $id; done); STRICT=0; fi

pass=0; fail=0
for id in $IDS; do
  g="$OUT/logs/$id.serial"; r="$REF/$id.log"
  if [ ! -f "$r" ]; then echo "SEM REFERENCIA  $id"; fail=$((fail+1)); continue; fi
  if [ ! -f "$g" ]; then echo "AUSENTE         $id"; fail=$((fail+1)); continue; fi
  if diff -q <(norm "$g" $id) <(norm "$r" $id) >/dev/null && [ "$(delta "$g")" = "$(delta "$r")" ]; then
    echo "OK              $id"; pass=$((pass+1))
  else
    echo "DIFERE          $id"; diff <(norm "$g" $id) <(norm "$r" $id) | head -6 | sed 's/^/                /'
    fail=$((fail+1))
  fi
done
echo "---"; echo "iguais: $pass   diferentes/ausentes: $fail"
[ $fail -eq 0 ]
