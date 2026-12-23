#!/bin/sh
# SPDX-License-Identifier: LicenseRef-MITNC-1.0
# Build a self-contained Ubuntu amd64 .deb with prebuilt Rust binaries and a
# DKMS source tree for the kernel module.
set -eu

PROJECT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
VERSION=$(awk -F'"' '/^version = /{print $2; exit}' "$PROJECT_DIR/Cargo.toml")
PKG=redmi-g-2021-linux
PKG_VERSION="$VERSION"
ARCH=$(dpkg --print-architecture)
DIST="$PROJECT_DIR/dist"
STAGE=$(mktemp -d)
trap 'rm -rf "$STAGE"' EXIT HUP INT TERM

if ! command -v dpkg-deb >/dev/null 2>&1; then
    echo "dpkg-deb is required" >&2
    exit 1
fi
if [ -z "$VERSION" ]; then
    echo "could not read workspace version from Cargo.toml" >&2
    exit 1
fi

cargo build --release --locked --manifest-path "$PROJECT_DIR/Cargo.toml" \
    -p redmi-g-control -p redmi-g-indicator

install -Dm755 "$PROJECT_DIR/target/release/redmi-g-control" \
    "$STAGE/usr/bin/redmi-g-control"
install -Dm755 "$PROJECT_DIR/target/release/redmi-g-indicator" \
    "$STAGE/usr/bin/redmi-g-indicator"
install -Dm644 "$PROJECT_DIR/assets/icons/redmi-g-control.svg" \
    "$STAGE/usr/share/icons/hicolor/scalable/apps/redmi-g-control.svg"

render() {
    install -d "$(dirname "$2")"
    sed -e "s|@VERSION@|$VERSION|g" \
        -e "s|@BINDIR@|/usr/bin|g" \
        -e "s|@PROJECT_DIR@|/usr/libexec/redmi-g-2021|g" \
        "$1" > "$2"
    chmod 644 "$2"
}

render "$PROJECT_DIR/contrib/redmi-g-control.desktop.in" \
    "$STAGE/usr/share/applications/io.github.hialuoy.RedmiGControl.desktop"
render "$PROJECT_DIR/contrib/redmi-g-control-autostart.desktop.in" \
    "$STAGE/etc/xdg/autostart/redmi-g-control.desktop"
render "$PROJECT_DIR/contrib/redmi-g-indicator-autostart.desktop.in" \
    "$STAGE/etc/xdg/autostart/redmi-g-indicator.desktop"

install -Dm755 "$PROJECT_DIR/profile-notify.sh" \
    "$STAGE/usr/libexec/redmi-g-2021/profile-notify.sh"
install -Dm755 "$PROJECT_DIR/contrib/redmi-profile-helper" \
    "$STAGE/usr/libexec/redmi-g-2021/redmi-profile-helper"
render "$PROJECT_DIR/contrib/redmi-profile-notify.service.in" \
    "$STAGE/usr/lib/systemd/user/redmi-profile-notify.service"
install -d "$STAGE/etc/systemd/user/default.target.wants"
ln -s /usr/lib/systemd/user/redmi-profile-notify.service \
    "$STAGE/etc/systemd/user/default.target.wants/redmi-profile-notify.service"

install -Dm644 "$PROJECT_DIR/packaging/redmi-profile-control.rules" \
    "$STAGE/etc/polkit-1/rules.d/50-redmi-profile-control.rules"
install -Dm644 "$PROJECT_DIR/contrib/redmi-wmi-blacklist.conf" \
    "$STAGE/etc/modprobe.d/redmi-wmi-blacklist.conf"
install -Dm644 "$PROJECT_DIR/contrib/bitland-mifs-wmi.modules-load.conf" \
    "$STAGE/etc/modules-load.d/bitland-mifs-wmi.conf"
install -Dm644 "$PROJECT_DIR/contrib/70-redmi-ppd-rebind.rules" \
    "$STAGE/etc/udev/rules.d/70-redmi-ppd-rebind.rules"
install -Dm644 "$PROJECT_DIR/contrib/redmi-ppd-rebind.service" \
    "$STAGE/etc/systemd/system/redmi-ppd-rebind.service"

# DKMS source tree.
DKMS_DIR="$STAGE/usr/src/bitland-mifs-wmi-$VERSION"
install -Dm644 "$PROJECT_DIR/bitland-mifs-wmi.c" "$DKMS_DIR/bitland-mifs-wmi.c"
install -Dm644 "$PROJECT_DIR/Makefile" "$DKMS_DIR/Makefile"
render "$PROJECT_DIR/packaging/dkms.conf.in" "$DKMS_DIR/dkms.conf"
chmod 644 "$DKMS_DIR/dkms.conf"

install -Dm644 "$PROJECT_DIR/README.md" \
    "$STAGE/usr/share/doc/$PKG/README.md"
install -Dm644 "$PROJECT_DIR/LICENSE" \
    "$STAGE/usr/share/doc/$PKG/LICENSE"
install -Dm644 "$PROJECT_DIR/COPYING.GPL-2.0-or-later" \
    "$STAGE/usr/share/doc/$PKG/COPYING.GPL-2.0-or-later"
install -Dm644 "$PROJECT_DIR/packaging/copyright" \
    "$STAGE/usr/share/doc/$PKG/copyright"

render "$PROJECT_DIR/packaging/postinst.in" "$STAGE/DEBIAN/postinst"
render "$PROJECT_DIR/packaging/prerm.in" "$STAGE/DEBIAN/prerm"
render "$PROJECT_DIR/packaging/postrm.in" "$STAGE/DEBIAN/postrm"
chmod 755 "$STAGE/DEBIAN/postinst" \
    "$STAGE/DEBIAN/prerm" \
    "$STAGE/DEBIAN/postrm"

cat > "$STAGE/DEBIAN/conffiles" <<'EOF'
/etc/modprobe.d/redmi-wmi-blacklist.conf
/etc/modules-load.d/bitland-mifs-wmi.conf
/etc/udev/rules.d/70-redmi-ppd-rebind.rules
/etc/systemd/system/redmi-ppd-rebind.service
/etc/polkit-1/rules.d/50-redmi-profile-control.rules
/etc/xdg/autostart/redmi-g-control.desktop
/etc/xdg/autostart/redmi-g-indicator.desktop
EOF
chmod 644 "$STAGE/DEBIAN/conffiles"

INSTALLED_SIZE=$(du -sk "$STAGE" | awk '{print $1}')
cat > "$STAGE/DEBIAN/control" <<EOF
Package: $PKG
Version: $PKG_VERSION
Section: utils
Priority: optional
Architecture: $ARCH
Maintainer: Aluoy <hialuoy@users.noreply.github.com>
Installed-Size: $INSTALLED_SIZE
Depends: libgtk-4-1 (>= 4.10), libc6, dkms, linux-headers-generic-hwe-26.04 | linux-headers-generic, power-profiles-daemon, pkexec, libnotify-bin, bash
Recommends: nvidia-utils-595
Homepage: https://github.com/hialuoy/redmi-g-2021-linux
Description: Redmi G 2021 performance-mode driver, Rust GTK4 panel and top-bar indicator
 Custom bitland-mifs-wmi kernel driver for the Redmi G 2021 (TIMI A7S /
 TM2037), installed through DKMS, with platform-profile / PPD integration.
 Includes the Rust GTK4 control and statistics windows, the Rust
 StatusNotifierItem top-bar indicator, notifications and autostart.
EOF
chmod 644 "$STAGE/DEBIAN/control"

mkdir -p "$DIST"
dpkg-deb --build --root-owner-group "$STAGE" \
    "$DIST/${PKG}_${PKG_VERSION}_${ARCH}.deb"
echo "Built $DIST/${PKG}_${PKG_VERSION}_${ARCH}.deb"
