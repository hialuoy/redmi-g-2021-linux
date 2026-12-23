#!/bin/sh
# SPDX-License-Identifier: LicenseRef-MITNC-1.0
# Temporarily roll back the experimental Redmi G 2021 driver for this boot and
# restore the stock redmi_wmi driver. Persistent configuration remains, so the
# experimental driver returns after a reboot. For a full uninstall, follow the
# "完整卸载驱动和桌面集成" section in README.md.
# Run with sudo:
#   sudo sh ./revert.sh
set -u

rmmod bitland_mifs_wmi 2>/dev/null || true
modprobe redmi_wmi 2>/dev/null || true

echo "=== active drivers ==="
lsmod | grep -E 'bitland_mifs_wmi|redmi_wmi' || true
echo "=== platform profile ==="
cat /sys/firmware/acpi/platform_profile 2>/dev/null || echo "platform_profile interface not present"
