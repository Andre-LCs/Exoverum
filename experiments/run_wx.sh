#!/bin/bash
# Violacao de W^X no ELF do kernel (segmento de texto com PF_W), com o hash coerente embutido no bootloader.
# Resultado esperado: o bootloader recusa a imagem (t_wx2). Usa o kernel padrao (sem feature exp).
cd "$(dirname "$0")/.."
. experiments/env.sh || exit 1
B="-Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem"
mkdir -p "$OUT/logs" "$OUT/img"
cargo build --release -p kernel --target x86_64-unknown-none $B >/dev/null 2>&1 || { echo "ERRO build kernel"; exit 1; }
python3 - << 'PY'
import os,struct
d=bytearray(open("target/x86_64-unknown-none/release/kernel","rb").read())
phoff=struct.unpack_from("<Q",d,32)[0]
fl=struct.unpack_from("<I",d,phoff+4)[0]
struct.pack_into("<I",d,phoff+4,fl|2)
print("phdr0 (texto) flags:",fl,"->",struct.unpack_from("<I",d,phoff+4)[0])
open(os.environ["OUT"]+"/img/k_wx.elf","wb").write(d)
PY
H=$(sha256sum $OUT/img/k_wx.elf | awk '{print $1}'); echo "hash do ELF adulterado embutido no bootloader: ${H:0:16}..."
export EXOVERUM_KERNEL_SHA256=$H; touch bootloader/src/lib.rs
cargo build --release -p bootloader $B >/dev/null 2>&1 && echo "bootloader recompilado com esse hash"
ID=t_wx2; E=$OUT/img/$ID; rm -rf $E; mkdir -p $E/EFI/BOOT
cp target/x86_64-unknown-uefi/release/bootloader.efi $E/EFI/BOOT/BOOTX64.EFI; cp $OUT/img/k_wx.elf $E/EFI/BOOT/kernel.elf
dd if=/dev/zero of=$OUT/img/$ID.img bs=1M count=33 status=none; mkfs.fat -F 32 -n EXOVERUM $OUT/img/$ID.img >/dev/null; mcopy -i $OUT/img/$ID.img -s $E/EFI ::/
cp $OVMF_VARS $OUT/img/$ID.vars; rm -f $OUT/logs/$ID.serial
qemu-system-x86_64 -machine q35 -m 256M -display none -no-reboot -serial file:$OUT/logs/$ID.serial \
  -drive if=pflash,format=raw,readonly=on,file=$OVMF_CODE -drive if=pflash,format=raw,file=$OUT/img/$ID.vars -drive format=raw,file=$OUT/img/$ID.img >/dev/null 2>&1 &
QP=$!; T0=$(date +%s)
while kill -0 $QP 2>/dev/null; do sleep 0.4
  grep -aq "ring 3 exit; halting\|\[boot\] error" $OUT/logs/$ID.serial 2>/dev/null && { sleep 0.5; break; }
  [ $(( $(date +%s) - T0 )) -ge 14 ] && break
done; kill $QP 2>/dev/null; wait $QP 2>/dev/null
rm -rf $E $OUT/img/$ID.img $OUT/img/$ID.vars $OUT/img/k_*.elf
echo "== t_wx2: $(grep -a '\[boot\] error\|ring 3 exit' $OUT/logs/$ID.serial | tr -d '\r' | tr '\n' '|') | kernel iniciou: $(grep -ac '\[kernel\] hello' $OUT/logs/$ID.serial)"
tr -d '\r' < $OUT/logs/$ID.serial | grep -a "boot\]" | tail -4
