#!/bin/bash
# Integridade da cadeia de boot: kernel padrao (sem feature exp), imagem original vs adulterada.
# Casos: t_ctrl (controle), t_flip (1 byte alterado), t_trunc (ELF truncado).
# O teste de violacao W^X (t_wx2) esta em run_wx.sh, que recompila o bootloader com o hash coerente.
cd "$(dirname "$0")/.."
. experiments/env.sh || exit 1
B="-Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem"
mkdir -p "$OUT/logs" "$OUT/img"
cargo build --release -p kernel --target x86_64-unknown-none $B >/dev/null 2>&1 || { echo "ERRO build kernel"; exit 1; }
K=target/x86_64-unknown-none/release/kernel
export EXOVERUM_KERNEL_SHA256=$(sha256sum $K | awk '{print $1}')
touch bootloader/src/lib.rs
cargo build --release -p bootloader $B >/dev/null 2>&1 || { echo "ERRO build bootloader"; exit 1; }
echo "kernel: $(stat -c %s $K) bytes, sha256 embutido: ${EXOVERUM_KERNEL_SHA256:0:16}..."
run() { # $1=id $2=arquivo_kernel
  ID=$1; E=$OUT/img/$ID; rm -rf $E; mkdir -p $E/EFI/BOOT
  cp target/x86_64-unknown-uefi/release/bootloader.efi $E/EFI/BOOT/BOOTX64.EFI
  cp $2 $E/EFI/BOOT/kernel.elf
  dd if=/dev/zero of=$OUT/img/$ID.img bs=1M count=33 status=none; mkfs.fat -F 32 -n EXOVERUM $OUT/img/$ID.img >/dev/null
  mcopy -i $OUT/img/$ID.img -s $E/EFI ::/
  cp $OVMF_VARS $OUT/img/$ID.vars; rm -f $OUT/logs/$ID.serial
  qemu-system-x86_64 -machine q35 -m 256M -display none -no-reboot -serial file:$OUT/logs/$ID.serial \
    -drive if=pflash,format=raw,readonly=on,file=$OVMF_CODE \
    -drive if=pflash,format=raw,file=$OUT/img/$ID.vars -drive format=raw,file=$OUT/img/$ID.img >/dev/null 2>&1 &
  QP=$!; T0=$(date +%s)
  while kill -0 $QP 2>/dev/null; do sleep 0.4
    grep -aq "ring 3 exit; halting\|\[boot\] error\|PANIC" $OUT/logs/$ID.serial 2>/dev/null && { sleep 0.5; break; }
    [ $(( $(date +%s) - T0 )) -ge 14 ] && break
  done; kill $QP 2>/dev/null; wait $QP 2>/dev/null; rm -rf $E $OUT/img/$ID.img $OUT/img/$ID.vars
  echo "== $ID: $(grep -a '\[boot\] error\|ring 3 exit' $OUT/logs/$ID.serial | tr -d '\r' | tr '\n' '|') | kernel iniciou: $(grep -ac '\[kernel\] hello' $OUT/logs/$ID.serial)"
}
run t_ctrl $K
python3 - << 'PY'
import os
d=bytearray(open("target/x86_64-unknown-none/release/kernel","rb").read())
# 1 byte alterado dentro do segmento .rodata (offset de arquivo 0x5000, apos cabecalhos)
off=0x5000+8; d[off]^=0x01; open(os.environ["OUT"]+"/img/k_flip.elf","wb").write(d)
open(os.environ["OUT"]+"/img/k_trunc.elf","wb").write(d[:len(d)-4096])
PY
run t_flip $OUT/img/k_flip.elf
run t_trunc $OUT/img/k_trunc.elf
rm -f $OUT/img/k_*.elf
