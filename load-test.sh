#!/bin/sh
# SPDX-License-Identifier: LicenseRef-MITNC-1.0
# Manual loader for the Redmi G 2021 performance-mode driver (current boot).
# Run with sudo:
#   sudo sh ./load-test.sh [ops_mode=auto|bitland|redmi-g|redmi-g-2021|redmi-book]
# The persistent setup (installed module, blacklist, modules-load, PPD rebind)
# is described in README.md; this script only loads the module for this boot.
set -u

PROJECT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
KO="$PROJECT_DIR/bitland-mifs-wmi.ko"

if [ ! -f "$KO" ]; then
	echo "missing $KO" >&2
	exit 1
fi

if lsmod | grep -q '^bitland_mifs_wmi '; then
	echo "unloading previous bitland_mifs_wmi..."
	rmmod bitland_mifs_wmi || exit 1
fi

if lsmod | grep -q '^redmi_wmi '; then
	echo "unloading stock redmi_wmi..."
	modprobe -r redmi_wmi || echo "WARN: could not unload redmi_wmi"
fi

# insmod does not resolve module dependencies.  redmi_wmi was the only
# user of sparse_keymap, so modprobe -r removed it above.  Load the two
# modules this driver depends on before insmod.
modprobe -q wmi || echo "WARN: could not load wmi"
modprobe -q sparse_keymap || echo "WARN: could not load sparse_keymap"

echo "loading $KO $*"
insmod "$KO" "$@" || exit 1
sleep 1

echo "=== recent kernel messages ==="
dmesg | grep -iE 'bitland|redmi-wmi|MIFS|platform_profile|platform profile' | tail -40

echo "=== WMI device bindings ==="
for d in \
	/sys/bus/wmi/devices/B60BFB48-3E5B-49E4-A0E9-8CFFE1B3434B \
	/sys/bus/wmi/devices/46C93E13-EE9B-4262-8488-563BCA757FEF; do
	printf '%s -> ' "$(basename "$d")"
	if [ -e "$d/driver" ]; then
		basename "$(readlink -f "$d/driver")"
	else
		echo "unbound"
	fi
done

echo "=== platform profile ==="
if [ -e /sys/firmware/acpi/platform_profile ]; then
	echo "choices: $(cat /sys/firmware/acpi/platform_profile_choices 2>/dev/null)"
	echo "current: $(cat /sys/firmware/acpi/platform_profile 2>/dev/null)"
else
	echo "platform_profile interface not present"
fi

echo "=== module ==="
lsmod | grep bitland || true

echo "=== input devices ==="
grep -i -A2 -B1 'bitland\|redmibook' /proc/bus/input/devices | head -30
