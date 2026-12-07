#!/bin/bash
# Integridade da cadeia de boot: kernel padrao (sem feature exp), imagem original vs adulterada.
cd "$(dirname "$0")"
. ./env.sh || exit 1
B="-Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem"
mkdir -p logs img
cargo build --release -p kernel --target x86_64-unknown-none $B >/dev/null 2>&1 || { echo "ERRO build kernel"; exit 1; }
K=target/x86_64-unknown-none/release/kernel
export EXOVERUM_KERNEL_SHA256=$(sha256sum $K | awk '{print $1}')
touch bootloader/src/lib.rs
cargo build --release -p bootloader $B >/dev/null 2>&1 || { echo "ERRO build bootloader"; exit 1; }
echo "kernel: $(stat -c %s $K) bytes, sha256 embutido: ${EXOVERUM_KERNEL_SHA256:0:16}..."
run() { # $1=id $2=arquivo_kernel
  ID=$1; E=img/$ID; rm -rf $E; mkdir -p $E/EFI/BOOT
  cp target/x86_64-unknown-uefi/release/bootloader.efi $E/EFI/BOOT/BOOTX64.EFI
  cp $2 $E/EFI/BOOT/kernel.elf
  dd if=/dev/zero of=img/$ID.img bs=1M count=33 status=none; mkfs.fat -F 32 -n EXOVERUM img/$ID.img >/dev/null
  mcopy -i img/$ID.img -s $E/EFI ::/
  cp $OVMF_VARS img/$ID.vars; rm -f logs/$ID.serial
  qemu-system-x86_64 -machine q35 -m 256M -display none -no-reboot -serial file:logs/$ID.serial \
    -drive if=pflash,format=raw,readonly=on,file=$OVMF_CODE \
    -drive if=pflash,format=raw,file=img/$ID.vars -drive format=raw,file=img/$ID.img >/dev/null 2>&1 &
  QP=$!; T0=$(date +%s)
  while kill -0 $QP 2>/dev/null; do sleep 0.4
    grep -aq "ring 3 exit; halting\|\[boot\] error\|PANIC" logs/$ID.serial 2>/dev/null && { sleep 0.5; break; }
    [ $(( $(date +%s) - T0 )) -ge 14 ] && break
  done; kill $QP 2>/dev/null; wait $QP 2>/dev/null; rm -rf $E img/$ID.img img/$ID.vars
  echo "== $ID: $(grep -a '\[boot\] error\|ring 3 exit' logs/$ID.serial | tr -d '\r' | tr '\n' '|') | kernel iniciou: $(grep -ac '\[kernel\] hello' logs/$ID.serial)"
}
run t_ctrl $K
python3 - << 'PY'
d=bytearray(open("target/x86_64-unknown-none/release/kernel","rb").read())
# 1 byte alterado dentro do segmento .rodata (offset de arquivo 0x5000, apos cabecalhos)
off=0x5000+8; d[off]^=0x01; open("img/k_flip.elf","wb").write(d)
open("img/k_trunc.elf","wb").write(d[:len(d)-4096])
# segmento de texto marcado como gravavel (viola W^X): PF_W no 2o program header (offset 64+56+4)
e=bytearray(open("target/x86_64-unknown-none/release/kernel","rb").read()); e[64+56+4]|=2; open("img/k_wx.elf","wb").write(e)
PY
run t_flip img/k_flip.elf
run t_trunc img/k_trunc.elf
run t_wx img/k_wx.elf
rm -f img/k_*.elf
