#!/bin/sh
# SPDX-License-Identifier: LicenseRef-MITNC-1.0
# Build and install the custom driver, boot-time module selection and PPD
# rebind integration. Run from the project directory with sudo:
#   sudo sh scripts/install-driver.sh
set -eu

if [ "$(id -u)" -ne 0 ]; then
    echo "run this script with sudo" >&2
    exit 1
fi

PROJECT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
TARGET_USER=${SUDO_USER:-}
if [ -z "$TARGET_USER" ] || [ "$TARGET_USER" = "root" ]; then
    echo "run with sudo from the desktop user account (SUDO_USER is not set)" >&2
    exit 1
fi

KERNEL=$(uname -r)
KBUILD="/lib/modules/$KERNEL/build"
if [ ! -d "$KBUILD" ]; then
    echo "missing kernel headers: $KBUILD" >&2
    echo "install linux-headers-$KERNEL first" >&2
    exit 1
fi

make -C "$KBUILD" M="$PROJECT_DIR" modules

install -D -o root -g root -m 644 "$PROJECT_DIR/bitland-mifs-wmi.ko" \
    "/lib/modules/$KERNEL/updates/bitland-mifs-wmi.ko"
depmod -a "$KERNEL"

install -D -o root -g root -m 644 \
    "$PROJECT_DIR/contrib/redmi-wmi-blacklist.conf" \
    /etc/modprobe.d/redmi-wmi-blacklist.conf
install -D -o root -g root -m 644 \
    "$PROJECT_DIR/contrib/bitland-mifs-wmi.modules-load.conf" \
    /etc/modules-load.d/bitland-mifs-wmi.conf
install -D -o root -g root -m 644 \
    "$PROJECT_DIR/contrib/70-redmi-ppd-rebind.rules" \
    /etc/udev/rules.d/70-redmi-ppd-rebind.rules
install -D -o root -g root -m 644 \
    "$PROJECT_DIR/contrib/redmi-ppd-rebind.service" \
    /etc/systemd/system/redmi-ppd-rebind.service
install -D -o root -g root -m 755 \
    "$PROJECT_DIR/contrib/redmi-profile-helper" \
    /usr/local/libexec/redmi-profile-helper
sed -e "s|@USER@|$TARGET_USER|g" \
    "$PROJECT_DIR/contrib/50-redmi-profile-control.rules.in" \
    > /etc/polkit-1/rules.d/50-redmi-profile-control.rules
chown root:root /etc/polkit-1/rules.d/50-redmi-profile-control.rules
chmod 644 /etc/polkit-1/rules.d/50-redmi-profile-control.rules

udevadm control --reload-rules
systemctl daemon-reload
modprobe -r bitland_mifs_wmi 2>/dev/null || true
modprobe -r redmi_wmi 2>/dev/null || true
modprobe bitland_mifs_wmi

echo "Driver installed and loaded. Check:"
echo "  cat /sys/firmware/acpi/platform_profile"
echo "  powerprofilesctl get"
echo "If the desktop UI is not installed yet, run: $PROJECT_DIR/scripts/install-ui.sh"
