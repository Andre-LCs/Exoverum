#!/bin/bash
# Compila o Exoverum (kernel padrao, sem experimentos) e abre o QEMU COM JANELA.
# A serial continua no terminal. Uso: ./run_visual.sh   (feche a janela do QEMU para sair)
cd "$(dirname "$0")/.."
. experiments/env.sh || exit 1
B="-Zbuild-std=core,compiler_builtins -Zbuild-std-features=compiler-builtins-mem"
mkdir -p "$OUT/img"
cargo build --release -p kernel --target x86_64-unknown-none $B || { echo "ERRO build kernel"; exit 1; }
K=target/x86_64-unknown-none/release/kernel
export EXOVERUM_KERNEL_SHA256=$(sha256sum $K | awk '{print $1}')
touch bootloader/src/lib.rs
cargo build --release -p bootloader $B || { echo "ERRO build bootloader"; exit 1; }
E=$OUT/img/visual
rm -rf $E; mkdir -p $E/EFI/BOOT
cp target/x86_64-unknown-uefi/release/bootloader.efi $E/EFI/BOOT/BOOTX64.EFI
cp $K $E/EFI/BOOT/kernel.elf
dd if=/dev/zero of=$OUT/img/visual.img bs=1M count=33 status=none
mkfs.fat -F 32 -n EXOVERUM $OUT/img/visual.img >/dev/null
mcopy -i $OUT/img/visual.img -s $E/EFI ::/
cp $OVMF_VARS $OUT/img/visual.vars
DISPLAY_OPT=${QDISPLAY:-gtk}
echo ">> abrindo QEMU (display=$DISPLAY_OPT); a serial aparece abaixo"
exec qemu-system-x86_64 -machine q35 -m 256M -display $DISPLAY_OPT -no-reboot \
  -serial stdio \
  -drive if=pflash,format=raw,readonly=on,file=$OVMF_CODE \
  -drive if=pflash,format=raw,file=$OUT/img/visual.vars \
  -drive format=raw,file=$OUT/img/visual.img
