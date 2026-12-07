#!/bin/bash
# Roda os 41 experimentos de isolamento (um de cada vez) e compara com experiments/reference.
# Uso: experiments/run_all.sh        (leva de 15 a 40 minutos, dependendo da maquina)
# Saidas: experiments/out/logs/<id>.serial e experiments/out/ambiente.txt
cd "$(dirname "$0")/.."
. experiments/env.sh || exit 1
IDS="seq reuse revc revr reent callee sc_ok sc_write sc_exec sc_call sc_readout sc_forge sc_spin sc_fault scen_ok scen_write scen_exec scen_call scen_readout scen_forge scen_spin scen_fault loop f_kread f_physmap f_null f_wcode f_nx f_hlt f_cli f_cr3 f_wmsr f_out f_in f_int21 f_int40 f_int3 f_syscall f_ud2 f_div0 f_ustack"
mkdir -p "$OUT/logs"
{
  echo "data: $(date -u +%FT%TZ)"
  echo "commit: $(git rev-parse --short HEAD 2>/dev/null)  $(git status --porcelain 2>/dev/null | wc -l) arquivos modificados"
  echo "rustc: $(rustc -V)"; echo "cargo: $(cargo -V)"
  echo "qemu: $(qemu-system-x86_64 --version | head -1)"
  echo "ovmf: $OVMF_CODE  sha256=$(sha256sum "$OVMF_CODE" | cut -c1-16)"
  echo "lld: $(${CARGO_TARGET_X86_64_UNKNOWN_NONE_LINKER} --version 2>/dev/null | head -1)"
  echo "so: $(uname -sr)"
} > "$OUT/ambiente.txt"
cat "$OUT/ambiente.txt"; echo
for id in $IDS; do
  for tent in 1 2 3; do
    lim=14; [ $tent -gt 1 ] && lim=45          # nova tentativa com limite maior se o harness nao chegou a iniciar
    experiments/run_exp.sh $id $lim || { echo "abortando: erro de build (veja experiments/README.md, secao Requisitos)"; exit 1; }
    grep -aq "\[exp\] id=$id" "$OUT/logs/$id.serial" 2>/dev/null && break
    echo "  ($id: o harness nao iniciou; tentativa $((tent+1)) de 3)"
  done
done
echo; experiments/compare.sh $IDS
