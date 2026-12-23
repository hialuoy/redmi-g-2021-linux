#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-MITNC-1.0
"""Ubuntu top-bar indicator for Redmi G 2021 performance modes."""

import os
import subprocess
import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("AyatanaAppIndicator3", "0.1")
from gi.repository import AyatanaAppIndicator3 as AppIndicator3  # noqa: E402
from gi.repository import Gio, GLib, Gtk  # noqa: E402

APP_ID = "io.github.aluoy.RedmiGControl"
APP_PATH = "/io/github/aluoy/RedmiGControl"
APP_SCRIPT = "/home/aluoy/strata-redmi-driver/redmi-g-control.py"
ICON_DIR = "/home/aluoy/.local/share/redmi-g-performance"

MODES = {
    "performance": {
        "label": "极速",
        "ppd": "performance",
        "color": "#ff6a3d",
    },
    "balanced": {
        "label": "均衡",
        "ppd": "balanced",
        "color": "#18e0ff",
    },
    "low-power": {
        "label": "节能",
        "ppd": "power-saver",
        "color": "#2fe6a8",
    },
}
MODE_ORDER = ("performance", "balanced", "low-power")


def read_profile():
    try:
        with open("/sys/firmware/acpi/platform_profile", encoding="utf-8") as f:
            return f.read().strip()
    except OSError:
        return None


def icon_for_color(color):
    os.makedirs(ICON_DIR, exist_ok=True)
    name = color.replace("#", "")
    path = os.path.join(ICON_DIR, f"redmi-{name}.svg")
    svg = f"""<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <rect x="7" y="7" width="114" height="114" rx="28" fill="#080d14"/>
  <rect x="8.5" y="8.5" width="111" height="111" rx="26.5" fill="none" stroke="{color}" stroke-width="3"/>
  <path d="M73 23 L40 69 H59 L54 105 L91 55 H70 Z" fill="{color}"/>
</svg>
"""
    try:
        with open(path, encoding="utf-8") as f:
            if f.read() == svg:
                return path
    except OSError:
        pass
    with open(path, "w", encoding="utf-8") as f:
        f.write(svg)
    return path


class RedmiIndicator:
    def __init__(self):
        self.current = None
        self.icon_paths = {
            mode: icon_for_color(info["color"])
            for mode, info in MODES.items()
        }

        self.indicator = AppIndicator3.Indicator.new(
            "redmi-g-performance",
            self.icon_paths["performance"],
            AppIndicator3.IndicatorCategory.SYSTEM_SERVICES,
        )
        self.indicator.set_status(AppIndicator3.IndicatorStatus.ACTIVE)
        self.indicator.set_title("Redmi G 性能模式")

        menu = Gtk.Menu()
        self.mode_items = {}
        for mode in MODE_ORDER:
            item = Gtk.MenuItem(label=MODES[mode]["label"])
            item.connect("activate", self.on_mode_activate, mode)
            menu.append(item)
            self.mode_items[mode] = item

        menu.append(Gtk.SeparatorMenuItem())
        stats_item = Gtk.MenuItem(label="打开性能统计")
        stats_item.connect("activate", lambda *_: self.open_stats())
        menu.append(stats_item)
        open_item = Gtk.MenuItem(label="打开控制面板")
        open_item.connect("activate", lambda *_: self.open_app())
        menu.append(open_item)
        quit_item = Gtk.MenuItem(label="退出控制程序")
        quit_item.connect("activate", lambda *_: self.quit_app())
        menu.append(quit_item)
        menu.show_all()
        self.menu = menu
        self.indicator.set_menu(menu)

        self.refresh()
        GLib.timeout_add_seconds(2, self.refresh)

    def refresh(self):
        profile = read_profile()
        if profile == self.current:
            return True
        self.current = profile
        info = MODES.get(profile)
        if info:
            self.indicator.set_icon_full(
                self.icon_paths[profile], info["label"]
            )
            self.indicator.set_label(info["label"], info["label"])
        else:
            self.indicator.set_icon_full(
                self.icon_paths["balanced"], "未加载"
            )
            self.indicator.set_label("未加载", "未加载")
        for mode, item in self.mode_items.items():
            item.set_sensitive(bool(info))
        return True

    def on_mode_activate(self, _item, mode):
        info = MODES[mode]
        Gio.DBus.system.call(
            "net.hadess.PowerProfiles",
            "/net/hadess/PowerProfiles",
            "org.freedesktop.DBus.Properties",
            "Set",
            GLib.Variant(
                "(ssv)",
                [
                    "net.hadess.PowerProfiles",
                    "ActiveProfile",
                    GLib.Variant("s", info["ppd"]),
                ],
            ),
            None,
            Gio.DBusCallFlags.NONE,
            -1,
            None,
            None,
        )
        GLib.timeout_add(300, self.refresh)

    def open_stats(self):
        Gio.DBus.session.call(
            APP_ID,
            APP_PATH,
            "org.gtk.Actions",
            "Activate",
            GLib.Variant("(sava{sv})", ["stats", [], {}]),
            None,
            Gio.DBusCallFlags.NONE,
            -1,
            None,
            None,
        )

    def open_app(self):
        def callback(bus, result):
            try:
                bus.call_finish(result)
            except GLib.Error:
                subprocess.Popen([sys.executable, APP_SCRIPT])

        Gio.DBus.session.call(
            APP_ID,
            APP_PATH,
            "org.freedesktop.Application",
            "Activate",
            GLib.Variant("(a{sv})", [{}]),
            None,
            Gio.DBusCallFlags.NONE,
            -1,
            None,
            callback,
        )

    def quit_app(self):
        Gio.DBus.session.call(
            APP_ID,
            APP_PATH,
            "org.gtk.Actions",
            "Activate",
            GLib.Variant("(sava{sv})", ["quit", [], {}]),
            None,
            Gio.DBusCallFlags.NONE,
            -1,
            None,
            None,
        )
        Gtk.main_quit()


if __name__ == "__main__":
    RedmiIndicator()
    Gtk.main()
