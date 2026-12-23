#!/bin/sh
# SPDX-License-Identifier: LicenseRef-MITNC-1.0
# Build and install the Rust control panel, top-bar indicator, launcher,
# autostart entries and desktop notification service for the current user.
set -eu

PROJECT_DIR=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
BINDIR=${BINDIR:-"$HOME/.local/bin"}
DATA_HOME=${XDG_DATA_HOME:-"$HOME/.local/share"}
CONFIG_HOME=${XDG_CONFIG_HOME:-"$HOME/.config"}
APPDIR="$DATA_HOME/applications"
AUTOSTART="$CONFIG_HOME/autostart"
UNITDIR="$CONFIG_HOME/systemd/user"
ICONDIR="$DATA_HOME/icons/hicolor/scalable/apps"

if ! command -v cargo >/dev/null 2>&1; then
    echo "cargo is required (install Rust: https://rustup.rs)" >&2
    exit 1
fi

cargo build --release --manifest-path "$PROJECT_DIR/Cargo.toml" \
    -p redmi-g-control -p redmi-g-indicator

install -Dm755 "$PROJECT_DIR/target/release/redmi-g-control" "$BINDIR/redmi-g-control"
install -Dm755 "$PROJECT_DIR/target/release/redmi-g-indicator" "$BINDIR/redmi-g-indicator"
install -Dm644 "$PROJECT_DIR/assets/icons/redmi-g-control.svg" \
    "$ICONDIR/redmi-g-control.svg"

install -d "$APPDIR" "$AUTOSTART" "$UNITDIR"
sed -e "s|@BINDIR@|$BINDIR|g" \
    "$PROJECT_DIR/contrib/redmi-g-control.desktop.in" \
    > "$APPDIR/io.github.hialuoy.RedmiGControl.desktop"
sed -e "s|@BINDIR@|$BINDIR|g" \
    "$PROJECT_DIR/contrib/redmi-g-control-autostart.desktop.in" \
    > "$AUTOSTART/redmi-g-control.desktop"
sed -e "s|@BINDIR@|$BINDIR|g" \
    "$PROJECT_DIR/contrib/redmi-g-indicator-autostart.desktop.in" \
    > "$AUTOSTART/redmi-g-indicator.desktop"
sed -e "s|@PROJECT_DIR@|$PROJECT_DIR|g" \
    "$PROJECT_DIR/contrib/redmi-profile-notify.service.in" \
    > "$UNITDIR/redmi-profile-notify.service"
rm -f "$APPDIR/redmi-g-control.desktop"
chmod 644 "$APPDIR/io.github.hialuoy.RedmiGControl.desktop" \
    "$AUTOSTART/redmi-g-control.desktop" \
    "$AUTOSTART/redmi-g-indicator.desktop" \
    "$UNITDIR/redmi-profile-notify.service"

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$DATA_HOME/icons/hicolor" 2>/dev/null || true
fi

if command -v systemctl >/dev/null 2>&1; then
    systemctl --user daemon-reload 2>/dev/null || true
    systemctl --user enable --now redmi-profile-notify.service 2>/dev/null || \
        echo "warning: could not enable redmi-profile-notify.service; run: systemctl --user enable --now redmi-profile-notify.service" >&2
fi

echo "Installed Rust panel and indicator to $BINDIR."
echo "Log out and back in (or start $BINDIR/redmi-g-indicator and $BINDIR/redmi-g-control --hidden)."
echo "For the kernel driver and PPD integration, run: sudo $PROJECT_DIR/scripts/install-driver.sh"
