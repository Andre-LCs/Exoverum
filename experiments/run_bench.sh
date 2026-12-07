#!/bin/bash
# Custo em instrucoes por operacao (QEMU -icount shift=0). Condicoes: com UART e sem UART.
cd "$(dirname "$0")/.."
. experiments/env.sh || exit 1
B="-Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem"
mkdir -p "$OUT/logs" "$OUT/img"
ID0=${1:-bench}
EXO_EXP=$ID0 cargo build --release -p kernel --target x86_64-unknown-none $B --features exp >/dev/null 2>&1 || { echo "ERRO build"; exit 1; }
K=target/x86_64-unknown-none/release/kernel
export EXOVERUM_KERNEL_SHA256=$(sha256sum $K | awk '{print $1}')
touch bootloader/src/lib.rs; cargo build --release -p bootloader $B >/dev/null 2>&1 || { echo "ERRO bootloader"; exit 1; }
E=$OUT/img/bench; rm -rf $E; mkdir -p $E/EFI/BOOT
cp target/x86_64-unknown-uefi/release/bootloader.efi $E/EFI/BOOT/BOOTX64.EFI; cp $K $E/EFI/BOOT/kernel.elf
dd if=/dev/zero of=$OUT/img/bench.img bs=1M count=33 status=none; mkfs.fat -F 32 -n EXOVERUM $OUT/img/bench.img >/dev/null; mcopy -i $OUT/img/bench.img -s $E/EFI ::/
run() { # $1=nome $2=modo(uart|nouart)
  N=$1; cp $OVMF_VARS $OUT/img/$N.vars; rm -f $OUT/logs/$N.serial $OUT/logs/$N.dbg
  if [ "$2" = uart ]; then SER="-serial file:$OUT/logs/$N.serial"; else SER="-serial none"; fi
  qemu-system-x86_64 -machine q35 -m 256M -display none -no-reboot -icount shift=0,sleep=off $SER -debugcon file:$OUT/logs/$N.dbg \
    -drive if=pflash,format=raw,readonly=on,file=$OVMF_CODE -drive if=pflash,format=raw,file=$OUT/img/$N.vars \
    -drive format=raw,file=$OUT/img/bench.img >/dev/null 2>&1 &
  QP=$!; T0=$(date +%s)
  while kill -0 $QP 2>/dev/null; do sleep 0.5
    grep -aq "r39 0x" $OUT/logs/$N.dbg 2>/dev/null && { sleep 0.5; break; }
    [ $(( $(date +%s) - T0 )) -ge ${LIM:-90} ] && break
  done; kill $QP 2>/dev/null; wait $QP 2>/dev/null; rm -f $OUT/img/$N.vars
  echo "$N ($2): $(( $(date +%s) - T0 ))s, linhas r*: $(grep -ac 'exp\] r[0-9]' $OUT/logs/$N.dbg)"
}
run ${ID0}_uart1 uart; run ${ID0}_uart2 uart; run ${ID0}_nouart1 nouart; run ${ID0}_nouart2 nouart
rm -rf $E $OUT/img/bench.img
