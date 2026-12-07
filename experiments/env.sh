# Ambiente comum dos scripts de experimento (usar com: . ./env.sh)
# Detecta lld, OVMF e ferramentas necessarias; falha com mensagem clara se faltar algo.

export RUSTC_BOOTSTRAP=1
export OUT=${OUT:-experiments/out}   # saidas (logs e imagens); ignorado pelo git   # permite -Zbuild-std fora do nightly

# --- linker: ld.lld (kernel) e lld-link (bootloader UEFI), incluindo nomes versionados ---
find_tool() { # find_tool nome-base -> imprime o primeiro encontrado
  for c in "$1" $(compgen -c "$1-" 2>/dev/null | sort -rV); do
    command -v "$c" >/dev/null 2>&1 && { echo "$c"; return 0; }
  done
  for d in /usr/lib/llvm-*/bin /usr/local/opt/llvm/bin /opt/homebrew/opt/llvm/bin; do
    for c in $(ls -d $d/$1 2>/dev/null); do echo "$c"; return 0; done
  done
  return 1
}
LD_LLD=$(find_tool ld.lld)  || { echo "ERRO: ld.lld nao encontrado (instale o pacote lld)"; return 1 2>/dev/null || exit 1; }
LLD_LINK=$(find_tool lld-link) || { echo "ERRO: lld-link nao encontrado (instale o pacote lld)"; return 1 2>/dev/null || exit 1; }
export CARGO_TARGET_X86_64_UNKNOWN_NONE_LINKER=$LD_LLD
export CARGO_TARGET_X86_64_UNKNOWN_UEFI_LINKER=$LLD_LINK

# --- OVMF (firmware UEFI): permite sobrescrever com OVMF_CODE=... OVMF_VARS=... ---
if [ -z "$OVMF_CODE" ] || [ -z "$OVMF_VARS" ]; then
  for dir in /usr/share/OVMF /usr/share/edk2/x64 /usr/share/edk2/ovmf /usr/share/edk2-ovmf/x64 \
             /usr/share/qemu /opt/homebrew/share/qemu /usr/local/share/qemu; do
    for pair in "OVMF_CODE_4M.fd:OVMF_VARS_4M.fd" "OVMF_CODE.4m.fd:OVMF_VARS.4m.fd" \
                "OVMF_CODE.fd:OVMF_VARS.fd" "edk2-x86_64-code.fd:edk2-i386-vars.fd"; do
      c=${pair%%:*}; v=${pair##*:}
      if [ -f "$dir/$c" ] && [ -f "$dir/$v" ]; then OVMF_CODE=$dir/$c; OVMF_VARS=$dir/$v; break 2; fi
    done
  done
fi
[ -f "$OVMF_CODE" ] && [ -f "$OVMF_VARS" ] || { echo "ERRO: OVMF nao encontrado. Instale 'ovmf' ou defina OVMF_CODE e OVMF_VARS."; return 1 2>/dev/null || exit 1; }
export OVMF_CODE OVMF_VARS

# --- demais ferramentas ---
for t in qemu-system-x86_64 mkfs.fat mcopy cargo sha256sum; do
  command -v $t >/dev/null 2>&1 || { echo "ERRO: '$t' nao encontrado (veja o README)"; return 1 2>/dev/null || exit 1; }
done
