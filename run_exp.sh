#!/bin/bash
# Uso: ./run_exp.sh <id> [limite_s] ; gera logs/<id>.serial e logs/<id>.qemu
cd "$(dirname "$0")"
ID=$1
. ./env.sh || exit 1
B="-Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem"
mkdir -p logs img
EXO_EXP=$ID cargo build --release -p kernel --target x86_64-unknown-none $B --features exp >/dev/null 2>&1 || { echo "$ID: ERRO de build"; exit 1; }
K=target/x86_64-unknown-none/release/kernel
export EXOVERUM_KERNEL_SHA256=$(sha256sum $K | awk '{print $1}')
touch bootloader/src/lib.rs
cargo build --release -p bootloader $B >/dev/null 2>&1 || { echo "$ID: ERRO build bootloader"; exit 1; }
E=img/$ID
rm -rf $E; mkdir -p $E/EFI/BOOT
cp target/x86_64-unknown-uefi/release/bootloader.efi $E/EFI/BOOT/BOOTX64.EFI
cp $K $E/EFI/BOOT/kernel.elf
dd if=/dev/zero of=img/$ID.img bs=1M count=33 status=none
mkfs.fat -F 32 -n EXOVERUM img/$ID.img >/dev/null
mcopy -i img/$ID.img -s $E/EFI ::/
cp $OVMF_VARS img/$ID.vars
rm -f logs/$ID.serial logs/$ID.qemu
SER="-serial file:logs/$ID.serial"
[ -n "$NOUART" ] && SER="-serial none -debugcon file:logs/$ID.serial"
qemu-system-x86_64 -machine q35 -m 256M -display none -no-reboot $QEXTRA \
  $SER -d int -D logs/$ID.qemu \
  -drive if=pflash,format=raw,readonly=on,file=$OVMF_CODE \
  -drive if=pflash,format=raw,file=img/$ID.vars \
  -drive format=raw,file=img/$ID.img >/dev/null 2>&1 &
QP=$!
LIM=${2:-14}; T0=$(date +%s); END=none
while kill -0 $QP 2>/dev/null; do
  sleep 0.4
  if grep -aq "ring 3 exit; halting\|exp\] exit reached\|ring-3 fault; halting\|EXCEPTION ring-0\|\[exp\] FAIL" logs/$ID.serial 2>/dev/null; then END=terminal; sleep 0.6; break; fi
  if [ $(( $(date +%s) - T0 )) -ge $LIM ]; then END=timeout; break; fi
done
kill $QP 2>/dev/null; wait $QP 2>/dev/null
rm -rf $E img/$ID.img img/$ID.vars
echo "$ID: fim=$END ; $(grep -ac '\[exp\]' logs/$ID.serial) linhas [exp]"
