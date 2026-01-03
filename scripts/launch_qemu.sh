#!/bin/bash -e
# -eオプションでエラー箇所でスクリプトが止まるように
## Example:
# dirname "$(dirname /bin/bash)" = dirname /bin = / 
# ${BASH_SOURCE:-$0} = if BASH_SOURCE else -$0 (=/bin/bash)
PROJ_ROOT="$(dirname "$(dirname "${BASH_SOURCE:-$0}")")" 
cd "${PROJ_ROOT}"

# 1. 第一引数に渡されたファイルを
PATH_TO_EFI="$1" 

rm -rf mnt
mkdir -p mnt/EFI/BOOT/

# 2. BOOTX64.EFIとして適切に配置
cp "${PATH_TO_EFI}" mnt/EFI/BOOT/BOOTX64.EFI

# 3. qemu起動
# 
qemu-system-x86_64 \
    -enable-kvm \
    -m 4G \
    -bios third_party/ovmf/RELEASEX64_OVMF.fd \
    -drive format=raw,file=fat:rw:mnt \
    -device isa-debug-exit,iobase=0xf4,iosize=0x01
