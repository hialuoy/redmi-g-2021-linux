#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-MITNC-1.0
# Show a desktop notification when the Redmi G platform profile changes
# (Fn+K / bitland-mifs-wmi).  Runs as a user systemd service.

set -u

PROFILE_FILE=/sys/firmware/acpi/platform_profile
NOTIFY=/usr/bin/notify-send
last=$(cat "$PROFILE_FILE" 2>/dev/null || true)

while true; do
    current=$(cat "$PROFILE_FILE" 2>/dev/null || true)

    if [ -n "$current" ] && [ "$current" != "$last" ]; then
        case "$current" in
            performance)
                title="极速模式"
                body="已切换"
                ;;
            balanced-performance)
                title="性能模式"
                body="已切换"
                ;;
            balanced)
                title="均衡模式"
                body="已切换"
                ;;
            low-power)
                title="节能模式"
                body="已切换"
                ;;
            *)
                title="模式已切换"
                body="请查看当前设置"
                ;;
        esac

        printf '%s -> %s\n' "$last" "$current" >&2
        "$NOTIFY" -a "模式提示" -i dialog-information "$title" "$body" \
            || printf 'notify-send failed (%s)\n' "$?" >&2
        last=$current
    fi

    sleep 0.5
done
