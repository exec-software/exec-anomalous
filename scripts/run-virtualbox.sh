#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 0 ]]; then
    echo "usage: $0" >&2
    exit 2
fi

if ! command -v VBoxManage >/dev/null 2>&1; then
    echo "VirtualBox is required, but VBoxManage is not on PATH" >&2
    exit 1
fi

repository_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
image_path="$repository_root/build/anomalous.img"
vdi_path="$repository_root/build/anomalous.vdi"
serial_log="$repository_root/build/virtualbox.log"
vm_name="${ANOMALOUS_VM_NAME:-Anomalous Dev [Threshold]}"
vm_frontend="${ANOMALOUS_VM_FRONTEND:-gui}"
vm_start="${ANOMALOUS_VM_START:-1}"
controller="Anomalous SATA"

if [[ "$vm_start" != "0" && "$vm_start" != "1" ]]; then
    echo "ANOMALOUS_VM_START must be 0 or 1" >&2
    exit 2
fi

if [[ ! -f "$image_path" ]]; then
    echo "missing $image_path; run 'make image' first" >&2
    exit 1
fi

if VBoxManage showvminfo "$vm_name" --machinereadable >/dev/null 2>&1; then
    state="$(VBoxManage showvminfo "$vm_name" --machinereadable | sed -n 's/^VMState="\(.*\)"/\1/p')"
    if [[ "$state" != "poweroff" && "$state" != "aborted" ]]; then
        echo "VirtualBox VM '$vm_name' must be powered off (current state: $state)" >&2
        exit 1
    fi
else
    VBoxManage createvm --name "$vm_name" --ostype Other_64 --register
fi

VBoxManage modifyvm "$vm_name" \
    --firmware bios \
    --memory 512 \
    --cpus 2 \
    --vram 32 \
    --graphicscontroller vmsvga \
    --boot1 disk \
    --boot2 none \
    --boot3 none \
    --boot4 none \
    --nic1 none \
    --uart1 0x3F8 4 \
    --uart-mode1 file "$serial_log"

if ! VBoxManage showvminfo "$vm_name" --machinereadable | grep -Fq '="Anomalous SATA"'; then
    VBoxManage storagectl "$vm_name" --name "$controller" --add sata --controller IntelAhci --portcount 1 --bootable on
fi

# Refresh only the medium attached to the dedicated Anomalous controller.
VBoxManage storageattach "$vm_name" \
    --storagectl "$controller" \
    --port 0 \
    --device 0 \
    --type hdd \
    --medium none >/dev/null 2>&1 || true
if [[ -e "$vdi_path" ]]; then
    if VBoxManage showmediuminfo disk "$vdi_path" >/dev/null 2>&1; then
        VBoxManage closemedium disk "$vdi_path" --delete
    else
        rm -f -- "$vdi_path"
    fi
fi
VBoxManage convertfromraw "$image_path" "$vdi_path" --format VDI
VBoxManage storageattach "$vm_name" \
    --storagectl "$controller" \
    --port 0 \
    --device 0 \
    --type hdd \
    --medium "$vdi_path"

echo "Serial events: $serial_log"
if [[ "$vm_start" == "0" ]]; then
    echo "VM configured and left powered off because ANOMALOUS_VM_START=0"
    exit 0
fi
echo "Starting '$vm_name' through the Anomalous Threshold loader"
VBoxManage startvm "$vm_name" --type "$vm_frontend"
