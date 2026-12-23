#!/usr/bin/env python3
# SPDX-License-Identifier: LicenseRef-MITNC-1.0
"""Redmi G 2021 performance-mode control GUI."""

import argparse
import glob
import math
import subprocess
import sys
import time

import cairo
import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_foreign("cairo")
from gi.repository import Gdk, Gio, GLib, Gtk  # noqa: E402

PROFILE_FILE = "/sys/firmware/acpi/platform_profile"
HELPER = "/usr/local/libexec/redmi-profile-helper"
LOAD_SCRIPT = "/home/aluoy/strata-redmi-driver/load-test.sh"

PPD_PROFILE = {
    "performance": "performance",
    "balanced": "balanced",
    "low-power": "power-saver",
}

MODE_META = {
    "performance": {
        "title": "极速模式",
        "icon": "power-profile-performance-symbolic",
        "hero": "hero-performance",
        "button": "极速",
    },
    "balanced": {
        "title": "均衡模式",
        "icon": "power-profile-balanced-symbolic",
        "hero": "hero-balanced",
        "button": "均衡",
    },
    "low-power": {
        "title": "节能模式",
        "icon": "power-profile-power-saver-symbolic",
        "hero": "hero-low-power",
        "button": "节能",
    },
}

MODE_ORDER = ("performance", "balanced", "low-power")
HERO_CLASSES = ("hero-performance", "hero-balanced", "hero-low-power")

MODE_COLORS = {
    "performance": (1.0, 0.416, 0.239),   # #ff6a3d 极速：橙红
    "balanced": (0.094, 0.878, 1.0),      # #18e0ff 均衡：青蓝
    "low-power": (0.184, 0.902, 0.659),   # #2fe6a8 节能：绿色
}
MODE_CLASS = {
    "performance": "mode-performance",
    "balanced": "mode-balanced",
    "low-power": "mode-low-power",
}
DEFAULT_COLOR = (0.094, 0.878, 1.0)
MODE_BASE = {
    "performance": (0.102, 0.051, 0.035),
    "balanced": (0.024, 0.075, 0.110),
    "low-power": (0.027, 0.082, 0.059),
}
CHART_GPU_LOAD = (0.094, 0.878, 1.0)
CHART_CPU = (1.0, 0.69, 0.13)
CHART_GPU_FREQ = (0.486, 0.361, 1.0)
CHART_FAN = (0.72, 0.90, 0.40)

STAT_SPECS = (
    ("load", "显卡负载", CHART_GPU_LOAD, 100.0),
    ("cpu_usage", "CPU 使用率", (0.18, 0.86, 0.66), 100.0),
    ("cpu_freq", "CPU 频率", CHART_CPU, 5000.0),
    ("gpu_freq", "GPU 频率", CHART_GPU_FREQ, 2500.0),
    ("gpu_temp", "GPU 温度", (1.0, 0.42, 0.25), 100.0),
    ("cpu_temp", "CPU 温度", (1.0, 0.72, 0.25), 100.0),
    ("gpu_power", "GPU 功耗", (1.0, 0.30, 0.42), 150.0),
    ("vram", "显存占用", (0.34, 0.65, 1.0), 6144.0),
    ("mem", "内存占用", (0.24, 0.80, 0.80), 100.0),
    ("fan", "风扇转速", CHART_FAN, 6000.0),
)
ROOT_CLASSES = {
    "performance": "root-performance",
    "balanced": "root-balanced",
    "low-power": "root-low-power",
}

CSS = """
@define-color bg #060a10;
@define-color panel #0d141e;
@define-color line rgba(255,255,255,0.065);
@define-color text #e8f3ff;
@define-color muted #7f93aa;
@define-color cyan #18e0ff;
@define-color violet #7c5cff;
@define-color green #2fe6a8;

window.redmi-window {
    background-color: transparent;
    background-image: none;
    color: @text;
}

.app-root {
    background-color: transparent;
    border-radius: 15px;
}

.app-header {
    background-color: transparent;
    padding: 10px 18px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
}

.window-control {
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    border-radius: 8px;
    padding: 6px;
    color: @muted;
}

.window-control:hover {
    background-color: rgba(255, 255, 255, 0.07);
    color: @text;
}

.window-control.close-button:hover {
    background-color: rgba(255, 77, 109, 0.22);
    color: #ff8fa3;
}

.logo {
    background-image: linear-gradient(145deg, #18e0ff, #7c5cff);
    color: #031018;
    font-size: 24px;
    font-weight: 900;
    border-radius: 13px;
    padding: 4px;
}

.brand-title {
    font-size: 15px;
    font-weight: 800;
    color: @text;
    transition: color 320ms ease;
}

.root-performance .brand-title {
    color: #ff6a3d;
}

.root-balanced .brand-title {
    color: #18e0ff;
}

.root-low-power .brand-title {
    color: #2fe6a8;
}

.root-performance .logo {
    background-image: linear-gradient(145deg, #ffc2ac, #ff6a3d);
}

.root-balanced .logo {
    background-image: linear-gradient(145deg, #a8f2ff, #18e0ff);
}

.root-low-power .logo {
    background-image: linear-gradient(145deg, #b5ffe8, #2fe6a8);
}

.root-performance .hero-card {
    background-image: linear-gradient(135deg, rgba(255, 106, 61, 0.16), rgba(255, 106, 61, 0.015));
}

.root-balanced .hero-card {
    background-image: linear-gradient(135deg, rgba(24, 224, 255, 0.12), rgba(124, 92, 255, 0.03));
}

.root-low-power .hero-card {
    background-image: linear-gradient(135deg, rgba(47, 230, 168, 0.12), rgba(47, 230, 168, 0.015));
}

.icon-button {
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    border-radius: 10px;
    padding: 8px;
    color: @muted;
}

.icon-button:hover {
    background-color: rgba(255, 255, 255, 0.06);
    color: @text;
}

.text-button {
    background-color: transparent;
    background-image: none;
    border: none;
    box-shadow: none;
    border-radius: 10px;
    padding: 6px 10px;
    color: @muted;
    font-size: 12px;
}

.text-button:hover {
    background-color: rgba(255, 255, 255, 0.06);
    color: @text;
}

.hero-card {
    background-color: @panel;
    background-image: linear-gradient(135deg, rgba(24, 224, 255, 0.075), rgba(124, 92, 255, 0.035));
    border: 1px solid rgba(24, 224, 255, 0.16);
    border-radius: 18px;
    padding: 16px;
}

.gauge-label {
    font-size: 10px;
    color: @muted;
}

.chart-name {
    font-size: 9px;
    color: @muted;
}

.chart-value {
    font-family: "DejaVu Sans Mono";
    font-size: 9px;
    color: @text;
}

.hero-card.hero-performance {
    border-color: rgba(255, 106, 61, 0.55);
    box-shadow: 0 0 38px rgba(255, 106, 61, 0.14);
}

.hero-card.hero-balanced {
    border-color: rgba(24, 224, 255, 0.50);
    box-shadow: 0 0 34px rgba(24, 224, 255, 0.12);
}

.hero-card.hero-low-power {
    border-color: rgba(47, 230, 168, 0.45);
    box-shadow: 0 0 32px rgba(47, 230, 168, 0.10);
}

.hero-icon {
    color: @cyan;
}

.mode-big {
    font-size: 34px;
    font-weight: 900;
    color: @text;
}

.hero-performance .hero-icon,
.hero-performance .mode-big {
    color: #ff6a3d;
}

.hero-balanced .hero-icon,
.hero-balanced .mode-big {
    color: #18e0ff;
}

.hero-low-power .hero-icon,
.hero-low-power .mode-big {
    color: #2fe6a8;
}

.mode-card {
    background-color: #0a111a;
    background-image: none;
    border: 1px solid rgba(255, 255, 255, 0.075);
    border-radius: 14px;
    padding: 8px 10px;
    box-shadow: none;
    color: #cfe0f5;
    transition: background-color 180ms ease, border-color 180ms ease, box-shadow 180ms ease;
}

.mode-card.mode-performance {
    color: #ff6a3d;
}

.mode-card.mode-balanced {
    color: #18e0ff;
}

.mode-card.mode-low-power {
    color: #2fe6a8;
}

.mode-card.mode-performance .mode-title {
    color: #ff6a3d;
}

.mode-card.mode-balanced .mode-title {
    color: #18e0ff;
}

.mode-card.mode-low-power .mode-title {
    color: #2fe6a8;
}

.mode-card.mode-performance:hover {
    border-color: rgba(255, 106, 61, 0.45);
    background-color: #1a1110;
}

.mode-card.mode-balanced:hover {
    border-color: rgba(24, 224, 255, 0.38);
    background-color: #0d1722;
}

.mode-card.mode-low-power:hover {
    border-color: rgba(47, 230, 168, 0.40);
    background-color: #0c1917;
}

.mode-card.mode-performance.active {
    background-image: linear-gradient(135deg, rgba(255, 106, 61, 0.24), rgba(255, 106, 61, 0.06));
    border-color: #ff6a3d;
    box-shadow: 0 0 22px rgba(255, 106, 61, 0.16);
}

.mode-card.mode-balanced.active {
    background-image: linear-gradient(135deg, rgba(24, 224, 255, 0.18), rgba(24, 224, 255, 0.05));
    border-color: #18e0ff;
    box-shadow: 0 0 22px rgba(24, 224, 255, 0.14);
}

.mode-card.mode-low-power.active {
    background-image: linear-gradient(135deg, rgba(47, 230, 168, 0.18), rgba(47, 230, 168, 0.05));
    border-color: #2fe6a8;
    box-shadow: 0 0 22px rgba(47, 230, 168, 0.14);
}

.mode-title {
    font-size: 14px;
    font-weight: 800;
    color: @text;
}

.load-button {
    background-image: linear-gradient(135deg, #18e0ff, #7c5cff);
    color: #031018;
    border: none;
    border-radius: 11px;
    padding: 9px 16px;
    font-size: 12px;
    font-weight: 800;
    box-shadow: none;
}

.load-button:hover {
    background-image: linear-gradient(135deg, #4ae8ff, #967cff);
}

.status {
    font-family: "DejaVu Sans Mono";
    font-size: 9px;
    color: @muted;
}
"""


def _num(value):
    if not value:
        return None
    try:
        return float(str(value).split()[0])
    except (ValueError, IndexError):
        return None


def read_profile():
    try:
        with open(PROFILE_FILE, encoding="utf-8") as f:
            return f.read().strip()
    except OSError:
        return None


def _power_value(line):
    try:
        return line.split(":", 1)[1].strip()
    except (IndexError, ValueError):
        return None


def read_gpu():
    try:
        basic = subprocess.run(
            [
                "nvidia-smi",
                "--query-gpu=power.draw,power.max_limit,temperature.gpu,"
                "clocks.sm,utilization.gpu,pstate,memory.used,memory.total",
                "--format=csv,noheader,nounits",
            ],
            capture_output=True, text=True, timeout=3,
        ).stdout
    except (OSError, subprocess.SubprocessError):
        return None

    try:
        detail = subprocess.run(
            ["nvidia-smi", "-q", "-d", "POWER"],
            capture_output=True, text=True, timeout=5,
        ).stdout
    except (OSError, subprocess.SubprocessError):
        detail = ""

    info = {
        "draw": None, "limit": None, "max": None,
        "temp": None, "clock": None, "util": None, "pstate": None,
        "mem_used": None, "mem_total": None,
    }

    # Only the first (GPU) block has real values; memory/module blocks are N/A.
    for line in detail.splitlines():
        if "Instantaneous Power Draw" in line and info["draw"] is None:
            info["draw"] = _power_value(line)
        elif "Current Power Limit" in line and info["limit"] is None:
            info["limit"] = _power_value(line)
        elif "Max Power Limit" in line and info["max"] is None:
            info["max"] = _power_value(line)

    first = next((line for line in basic.splitlines() if line.strip()), "")
    parts = [p.strip() for p in first.split(",")]
    if len(parts) >= 8:
        if info["draw"] is None:
            info["draw"] = f"{parts[0]} W"
        if info["max"] is None:
            info["max"] = f"{parts[1]} W"
        info["temp"] = f"{parts[2]} °C"
        info["clock"] = f"{parts[3]} MHz"
        info["util"] = f"{parts[4]} %"
        info["pstate"] = parts[5]
        info["mem_used"] = f"{parts[6]} MiB"
        info["mem_total"] = f"{parts[7]} MiB"

    info["draw_w"] = _num(info["draw"])
    info["util_pct"] = _num(info["util"])
    info["clock_mhz"] = _num(info["clock"])
    info["temp_c"] = _num(info["temp"])
    info["power_w"] = _num(info["draw"])
    info["mem_used_mib"] = _num(info["mem_used"])
    info["mem_total_mib"] = _num(info["mem_total"])
    return info


def read_cpu_freq_mhz():
    values = []
    for path in glob.glob("/sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq"):
        try:
            with open(path, encoding="utf-8") as f:
                values.append(int(f.read().strip()) / 1000.0)
        except (OSError, ValueError):
            pass
    return sum(values) / len(values) if values else None


def read_cpu_temp_c():
    for hwmon in glob.glob("/sys/class/hwmon/hwmon*"):
        try:
            with open(hwmon + "/name", encoding="utf-8") as f:
                name = f.read().strip()
        except OSError:
            continue
        if name not in ("k10temp", "coretemp", "zenpower"):
            continue
        try:
            with open(hwmon + "/temp1_input", encoding="utf-8") as f:
                return int(f.read().strip()) / 1000.0
        except (OSError, ValueError):
            continue
    return None


def read_fan_rpm():
    for path in glob.glob("/sys/class/hwmon/hwmon*/fan*_input"):
        try:
            with open(path, encoding="utf-8") as f:
                value = int(f.read().strip())
            if value > 0:
                return float(value)
        except (OSError, ValueError):
            pass
    return None


def read_mem_usage_pct():
    values = {}
    try:
        with open("/proc/meminfo", encoding="utf-8") as f:
            for line in f:
                if ":" in line:
                    key, value = line.split(":", 1)
                    values[key] = int(value.split()[0])
    except (OSError, ValueError):
        return None
    total = values.get("MemTotal")
    available = values.get("MemAvailable")
    if not total or available is None:
        return None
    return (total - available) / total * 100.0


class CpuUsage:
    def __init__(self):
        self._prev = self._read()

    @staticmethod
    def _read():
        try:
            with open("/proc/stat", encoding="utf-8") as f:
                parts = f.readline().split()
            values = [int(v) for v in parts[1:]]
            idle = values[3] + (values[4] if len(values) > 4 else 0)
            return sum(values), idle
        except (OSError, ValueError, IndexError):
            return None, None

    def sample(self):
        total, idle = self._read()
        prev_total, prev_idle = self._prev
        self._prev = (total, idle)
        if (
            total is None
            or prev_total is None
            or total <= prev_total
        ):
            return None
        busy_delta = (total - prev_total) - (idle - prev_idle)
        return max(0.0, min(100.0, busy_delta / (total - prev_total) * 100.0))


def set_profile_cli(mode):
    """Use the system power mode (PPD), which drives the EC platform profile."""
    target = PPD_PROFILE[mode]
    result = subprocess.run(
        ["/usr/bin/powerprofilesctl", "set", target],
        capture_output=True, text=True, timeout=60,
    )
    if result.returncode != 0:
        return result

    for _ in range(10):
        if read_profile() == mode:
            return result
        time.sleep(0.1)

    return subprocess.run(
        ["/usr/bin/pkexec", HELPER, "set", mode],
        capture_output=True, text=True, timeout=60,
    )


class MiniChart(Gtk.DrawingArea):
    """Compact line chart for GPU load, CPU frequency or GPU frequency."""

    SLOTS = 30

    def __init__(self, color, max_value, width=150, height=34):
        super().__init__()
        self.color = color
        self.max_value = max_value
        self.history = []
        self.set_content_width(width)
        self.set_content_height(height)
        self.set_hexpand(True)
        self.set_draw_func(self._draw)

    def set_history(self, history):
        self.history = list(history)
        self.queue_draw()

    def _draw(self, _area, cr, width, height):
        cr.set_source_rgba(1, 1, 1, 0.035)
        cr.rectangle(0, 0, width, height)
        cr.fill()
        cr.set_source_rgba(1, 1, 1, 0.07)
        cr.set_line_width(1)
        cr.move_to(0, height - 1)
        cr.line_to(width, height - 1)
        cr.stroke()

        if not self.history:
            return

        n = len(self.history)
        offset = self.SLOTS - n
        points = []
        for i, value in enumerate(self.history):
            x = (offset + i) * width / (self.SLOTS - 1)
            ratio = max(0.0, min(1.0, value / self.max_value))
            y = height - 2 - ratio * (height - 4)
            points.append((x, y))

        r, g, b = self.color
        fill = cairo.LinearGradient(0, 0, 0, height)
        fill.add_color_stop_rgba(0.0, r, g, b, 0.24)
        fill.add_color_stop_rgba(1.0, r, g, b, 0.0)
        cr.set_source(fill)
        cr.move_to(points[0][0], height)
        for x, y in points:
            cr.line_to(x, y)
        cr.line_to(points[-1][0], height)
        cr.close_path()
        cr.fill()

        cr.set_source_rgba(r, g, b, 1.0)
        cr.set_line_width(1.8)
        cr.move_to(*points[0])
        for point in points[1:]:
            cr.line_to(*point)
        cr.stroke()

        x, y = points[-1]
        cr.set_source_rgba(r, g, b, 1.0)
        cr.arc(x, y, 2.2, 0, 2 * math.pi)
        cr.fill()


class LoadBackground(Gtk.DrawingArea):
    """Animated mode-colored background whose glow follows GPU load."""

    def __init__(self):
        super().__init__()
        self.set_hexpand(True)
        self.set_vexpand(True)
        self.set_can_target(False)
        self.set_draw_func(self._draw)
        self._mode = None
        self._target = 0.0
        self._load = 0.0
        self._phase = 0.0
        self._last = 0
        self._tick_id = None

    def set_state(self, mode, load):
        self._mode = mode
        self._target = load if load is not None else 0.0
        if self._target > 1.0 and self._tick_id is None:
            self._last = GLib.get_monotonic_time()
            self._tick_id = self.add_tick_callback(self._tick)
        if self._target <= 1.0 and self._tick_id is None:
            self._load = 0.0
            self.queue_draw()

    def _tick(self, _widget, _clock):
        now = GLib.get_monotonic_time()
        dt = max(0.001, (now - self._last) / 1_000_000)
        self._last = now
        self._load += (self._target - self._load) * min(1.0, dt * 3.0)
        self._phase += dt * (0.55 + self._load / 100.0 * 1.8)
        if self._target <= 1.0 and self._load < 0.5:
            self._load = 0.0
            self._tick_id = None
            self.queue_draw()
            return False
        self.queue_draw()
        return True

    def _draw(self, _area, cr, width, height):
        radius = 15.0
        cr.new_sub_path()
        cr.arc(width - radius, radius, radius, -math.pi / 2, 0)
        cr.arc(width - radius, height - radius, radius, 0, math.pi / 2)
        cr.arc(radius, height - radius, radius, math.pi / 2, math.pi)
        cr.arc(radius, radius, radius, math.pi, 3 * math.pi / 2)
        cr.close_path()
        cr.clip()

        base = MODE_BASE.get(self._mode, (0.02, 0.04, 0.06))
        cr.set_source_rgb(*base)
        cr.paint()

        if self._load <= 1.0:
            return

        intensity = min(1.0, self._load / 100.0)
        r, g, b = MODE_COLORS.get(self._mode, DEFAULT_COLOR)
        for i in range(3):
            cx = width * (0.18 + 0.64 * (0.5 + 0.5 * math.sin(self._phase * 0.8 + i * 2.1)))
            cy = height * (0.20 + 0.60 * (0.5 + 0.5 * math.cos(self._phase * 0.6 + i * 1.7)))
            glow_radius = max(width, height) * (0.40 + i * 0.13)
            gradient = cairo.RadialGradient(cx, cy, 0, cx, cy, glow_radius)
            gradient.add_color_stop_rgba(0.0, r, g, b, 0.16 * intensity)
            gradient.add_color_stop_rgba(0.5, r, g, b, 0.06 * intensity)
            gradient.add_color_stop_rgba(1.0, r, g, b, 0.0)
            cr.set_source(gradient)
            cr.paint()


class ScanOverlay(Gtk.DrawingArea):
    """A cyan scan band that sweeps across the hero card on mode changes."""

    DURATION = 0.75

    def __init__(self):
        super().__init__()
        self.set_can_target(False)
        self.set_hexpand(True)
        self.set_vexpand(True)
        self.set_draw_func(self._draw)
        self._start = 0
        self._active = False
        self._tick_id = None
        self.color = DEFAULT_COLOR

    def start(self, color=None):
        if color is not None:
            self.color = color
        self._start = GLib.get_monotonic_time()
        self._active = True
        self.queue_draw()
        if self._tick_id is None:
            self._tick_id = self.add_tick_callback(self._tick)

    def _tick(self, _widget, _clock):
        elapsed = (GLib.get_monotonic_time() - self._start) / 1_000_000
        if elapsed >= self.DURATION:
            self._active = False
            self._tick_id = None
            self.queue_draw()
            return False
        self.queue_draw()
        return True

    def _draw(self, _area, cr, width, height):
        if not self._active:
            return
        elapsed = (GLib.get_monotonic_time() - self._start) / 1_000_000
        progress = max(0.0, min(1.0, elapsed / self.DURATION))
        alpha = math.sin(math.pi * progress) * 0.34
        x = -110 + (width + 220) * progress
        band_w = 180
        left = max(0.0, x - band_w / 2)
        right = min(float(width), x + band_w / 2)
        if right <= left:
            return
        r, g, b = self.color
        gradient = cairo.LinearGradient(x - band_w / 2, 0, x + band_w / 2, 0)
        gradient.add_color_stop_rgba(0.0, r, g, b, 0.0)
        gradient.add_color_stop_rgba(0.5, r, g, b, alpha)
        gradient.add_color_stop_rgba(1.0, r, g, b, 0.0)
        cr.set_source(gradient)
        cr.rectangle(left, 0, right - left, height)
        cr.fill()

        cr.set_source_rgba(min(1.0, r + 0.25), min(1.0, g + 0.08), min(1.0, b + 0.08), min(1.0, alpha * 2.0))
        cr.set_line_width(1.5)
        cr.move_to(x, 0)
        cr.line_to(x, height)
        cr.stroke()


class MainWindow(Gtk.ApplicationWindow):
    def __init__(self, app):
        super().__init__(application=app)
        self.set_title("Redmi G 性能控制")
        self.set_default_size(640, 300)
        self.set_size_request(640, 300)
        self.set_icon_name("redmi-g-control")
        self.set_decorated(False)
        self.add_css_class("redmi-window")
        self.mode_buttons = {}
        self.current_profile = None
        self.chart_values = {}
        self.charts = {}
        self.histories = {"load": [], "cpu": [], "gpu": []}

        header = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
        header.add_css_class("app-header")
        brand = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
        logo = Gtk.Label(label="G")
        logo.add_css_class("logo")
        logo.set_size_request(42, 42)
        logo.set_valign(Gtk.Align.CENTER)
        title = Gtk.Label(label="Redmi G 2021")
        title.add_css_class("brand-title")
        title.set_halign(Gtk.Align.START)
        brand.append(logo)
        brand.append(title)
        header.append(brand)
        spacer = Gtk.Box()
        spacer.set_hexpand(True)
        header.append(spacer)

        stats_button = Gtk.Button(label="统计")
        stats_button.add_css_class("text-button")
        stats_button.set_tooltip_text("打开性能统计窗口")
        stats_button.connect("clicked", self.open_stats)
        header.append(stats_button)

        refresh = Gtk.Button()
        refresh.set_child(Gtk.Image.new_from_icon_name("view-refresh-symbolic"))
        refresh.add_css_class("icon-button")
        refresh.set_tooltip_text("刷新")
        refresh.connect("clicked", lambda *_: self.refresh())
        header.append(refresh)

        controls = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=2)
        controls.set_valign(Gtk.Align.CENTER)
        for icon_name, tooltip, callback in (
            ("window-minimize-symbolic", "最小化", self.minimize),
            ("window-maximize-symbolic", "最大化", None),
            ("window-close-symbolic", "关闭", self.close),
        ):
            button = Gtk.Button()
            button.set_child(Gtk.Image.new_from_icon_name(icon_name))
            button.set_tooltip_text(tooltip)
            button.add_css_class("window-control")
            if icon_name == "window-close-symbolic":
                button.add_css_class("close-button")
            if callback is None:
                button.connect(
                    "clicked",
                    lambda _b: self.unmaximize()
                    if self.is_maximized()
                    else self.maximize(),
                )
            else:
                button.connect("clicked", lambda _b, cb=callback: cb())
            controls.append(button)
        header.append(controls)

        handle = Gtk.WindowHandle()
        handle.set_child(header)

        root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        root.add_css_class("app-root")
        self.root = root
        root.append(handle)

        outer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=15)
        outer.set_margin_top(10)
        outer.set_margin_bottom(14)
        outer.set_margin_start(20)
        outer.set_margin_end(20)
        root.append(outer)

        self.background = LoadBackground()
        window_overlay = Gtk.Overlay()
        window_overlay.set_child(self.background)
        window_overlay.add_overlay(root)
        self.set_child(window_overlay)

        hero = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=16)
        hero.add_css_class("hero-card")
        self.hero = hero

        self.mode_stack = Gtk.Stack()
        self.mode_stack.set_transition_type(Gtk.StackTransitionType.SLIDE_LEFT_RIGHT)
        self.mode_stack.set_transition_duration(280)
        self.mode_stack.set_hhomogeneous(True)
        self.mode_stack.set_vhomogeneous(True)
        for mode in MODE_ORDER:
            meta = MODE_META[mode]
            child = self._mode_child(meta["icon"], meta["title"])
            self.mode_stack.add_named(child, mode)
        offline = self._mode_child("dialog-warning-symbolic", "驱动未加载")
        self.mode_stack.add_named(offline, "offline")
        self.mode_stack.set_hexpand(True)
        self.mode_stack.set_valign(Gtk.Align.CENTER)
        hero.append(self.mode_stack)

        chart_column = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        chart_column.set_valign(Gtk.Align.CENTER)
        for key, title, color, max_value in (
            ("load", "显卡负载", CHART_GPU_LOAD, 100.0),
            ("cpu", "CPU 频率", CHART_CPU, 5000.0),
            ("gpu", "GPU 频率", CHART_GPU_FREQ, 2500.0),
        ):
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
            head = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
            name = Gtk.Label(label=title)
            name.add_css_class("chart-name")
            name.set_hexpand(True)
            name.set_halign(Gtk.Align.START)
            value = Gtk.Label(label="—")
            value.add_css_class("chart-value")
            value.set_halign(Gtk.Align.END)
            head.append(name)
            head.append(value)
            chart = MiniChart(color, max_value)
            box.append(head)
            box.append(chart)
            chart_column.append(box)
            self.chart_values[key] = value
            self.charts[key] = chart
        hero.append(chart_column)

        mode_column = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        mode_column.set_valign(Gtk.Align.CENTER)
        for mode in MODE_ORDER:
            meta = MODE_META[mode]
            button = Gtk.Button()
            button.add_css_class("mode-card")
            button.add_css_class(MODE_CLASS[mode])
            box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=8)
            box.set_halign(Gtk.Align.CENTER)
            icon = Gtk.Image.new_from_icon_name(meta["icon"])
            icon.set_pixel_size(18)
            icon.set_halign(Gtk.Align.CENTER)
            label = Gtk.Label(label=meta["button"])
            label.add_css_class("mode-title")
            box.append(icon)
            box.append(label)
            button.set_child(box)
            button.connect("clicked", self.on_mode_clicked, mode)
            self.mode_buttons[mode] = button
            mode_column.append(button)
        hero.append(mode_column)

        self.scan = ScanOverlay()
        self.hero_overlay = Gtk.Overlay()
        self.hero_overlay.set_child(hero)
        self.hero_overlay.add_overlay(self.scan)

        outer.append(self.hero_overlay)

        footer = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
        self.status_label = Gtk.Label()
        self.status_label.add_css_class("status")
        self.status_label.set_halign(Gtk.Align.START)
        self.status_label.set_hexpand(True)
        footer.append(self.status_label)
        self.load_button = Gtk.Button(label="加载实验驱动")
        self.load_button.add_css_class("load-button")
        self.load_button.set_tooltip_text("需要管理员授权")
        self.load_button.connect("clicked", self.on_load_clicked)
        self.load_button.set_visible(False)
        footer.append(self.load_button)
        outer.append(footer)

        self.refresh()
        GLib.timeout_add(2000, self.refresh)
        self.connect("close-request", self._on_close_request)

    def _on_close_request(self, *_args):
        self.hide()
        return True

    def open_stats(self, *_args):
        app = self.get_application()
        if getattr(app, "stats_window", None) is None:
            app.stats_window = StatsWindow(app)
        app.stats_window.present()

    @staticmethod
    def _mode_child(icon_name, title):
        box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=10)
        box.set_valign(Gtk.Align.CENTER)
        icon = Gtk.Image.new_from_icon_name(icon_name)
        icon.set_pixel_size(32)
        icon.add_css_class("hero-icon")
        label = Gtk.Label(label=title)
        label.add_css_class("mode-big")
        label.set_halign(Gtk.Align.START)
        box.append(icon)
        box.append(label)
        return box

    def _set_status(self, text):
        self.status_label.set_text(text)

    def refresh(self, *_args):
        profile = read_profile()

        if profile is None:
            self.current_profile = None
            self.mode_stack.set_visible_child_name("offline")
            for button in self.mode_buttons.values():
                button.set_sensitive(False)
                button.remove_css_class("active")
            for cls in HERO_CLASSES:
                self.hero.remove_css_class(cls)
            for cls in ROOT_CLASSES.values():
                self.root.remove_css_class(cls)
            self.load_button.set_visible(True)
            for history in self.histories.values():
                history.clear()
            for key in self.charts:
                self.charts[key].set_history([])
                self.chart_values[key].set_text("—")
            self.background.set_state(None, 0.0)
            return True

        if profile != self.current_profile:
            if self.current_profile is not None:
                self.scan.start(MODE_COLORS.get(profile, DEFAULT_COLOR))
            self.current_profile = profile

        self.mode_stack.set_visible_child_name(profile)
        for mode, button in self.mode_buttons.items():
            button.set_sensitive(True)
            if mode == profile:
                button.add_css_class("active")
            else:
                button.remove_css_class("active")
        self.load_button.set_visible(False)

        meta = MODE_META.get(profile, {})
        for cls in HERO_CLASSES:
            self.hero.remove_css_class(cls)
        if meta.get("hero"):
            self.hero.add_css_class(meta["hero"])
        for cls in ROOT_CLASSES.values():
            self.root.remove_css_class(cls)
        if profile in ROOT_CLASSES:
            self.root.add_css_class(ROOT_CLASSES[profile])

        gpu = read_gpu()
        cpu = read_cpu_freq_mhz()
        load = gpu["util_pct"] if gpu else None
        gpu_freq = gpu["clock_mhz"] if gpu else None

        for key, value in (("load", load), ("cpu", cpu), ("gpu", gpu_freq)):
            history = self.histories[key]
            if value is not None:
                history.append(value)
                if len(history) > 30:
                    del history[:-30]
            self.charts[key].set_history(history)

        self.chart_values["load"].set_text(
            f"{load:.0f}%" if load is not None else "—"
        )
        self.chart_values["cpu"].set_text(
            f"{cpu / 1000:.2f} GHz" if cpu is not None else "—"
        )
        self.chart_values["gpu"].set_text(
            f"{gpu_freq:.0f} MHz" if gpu_freq is not None else "—"
        )
        self.background.set_state(profile, load if load is not None else 0.0)
        return True

    def on_mode_clicked(self, _button, mode):
        meta = MODE_META.get(mode, {"title": mode})
        self.scan.start(MODE_COLORS.get(mode, DEFAULT_COLOR))
        self._set_status(f"正在切换到 {meta['title']} …")
        try:
            result = set_profile_cli(mode)
        except (OSError, subprocess.SubprocessError) as exc:
            self._set_status(f"切换失败：{exc}")
            return

        if result.returncode != 0:
            message = (result.stderr or result.stdout or "未知错误").strip()
            self._set_status(f"切换失败：{message.splitlines()[-1]}")
        else:
            self._set_status(f"已切换到 {meta['title']}")
        self.refresh()

    def on_load_clicked(self, _button):
        self._set_status("正在加载实验驱动（需要管理员授权）…")
        try:
            result = subprocess.run(
                ["/usr/bin/pkexec", LOAD_SCRIPT],
                capture_output=True, text=True, timeout=180,
            )
        except (OSError, subprocess.SubprocessError) as exc:
            self._set_status(f"加载失败：{exc}")
            return

        if result.returncode == 0:
            self._set_status("驱动已加载")
        else:
            message = (result.stderr or result.stdout or "未知错误").strip()
            self._set_status(f"加载失败：{message.splitlines()[-1]}")
        self.refresh()


class StatsWindow(Gtk.ApplicationWindow):
    def __init__(self, app):
        super().__init__(application=app)
        self.set_title("性能统计")
        self.set_default_size(1000, 540)
        self.set_size_request(900, 480)
        self.set_icon_name("redmi-g-control")
        self.set_decorated(False)
        self.add_css_class("redmi-window")
        self.current_profile = None
        self.cpu_usage = CpuUsage()
        self.chart_values = {}
        self.charts = {}
        self.histories = {key: [] for key, _title, _color, _max in STAT_SPECS}

        header = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
        header.add_css_class("app-header")
        brand = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=12)
        logo = Gtk.Label(label="G")
        logo.add_css_class("logo")
        logo.set_size_request(42, 42)
        logo.set_valign(Gtk.Align.CENTER)
        title = Gtk.Label(label="性能统计")
        title.add_css_class("brand-title")
        title.set_halign(Gtk.Align.START)
        brand.append(logo)
        brand.append(title)
        header.append(brand)
        spacer = Gtk.Box()
        spacer.set_hexpand(True)
        header.append(spacer)

        refresh = Gtk.Button()
        refresh.set_child(Gtk.Image.new_from_icon_name("view-refresh-symbolic"))
        refresh.add_css_class("icon-button")
        refresh.set_tooltip_text("刷新")
        refresh.connect("clicked", lambda *_: self.refresh())
        header.append(refresh)

        close = Gtk.Button()
        close.set_child(Gtk.Image.new_from_icon_name("window-close-symbolic"))
        close.add_css_class("window-control")
        close.add_css_class("close-button")
        close.set_tooltip_text("关闭")
        close.connect("clicked", lambda *_: self.hide())
        header.append(close)

        handle = Gtk.WindowHandle()
        handle.set_child(header)

        root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        root.add_css_class("app-root")
        self.root = root
        root.append(handle)

        outer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=12)
        outer.set_margin_top(12)
        outer.set_margin_bottom(14)
        outer.set_margin_start(18)
        outer.set_margin_end(18)
        root.append(outer)

        grid = Gtk.Grid()
        grid.set_column_spacing(12)
        grid.set_row_spacing(12)
        grid.set_column_homogeneous(True)
        grid.set_row_homogeneous(True)
        grid.set_hexpand(True)
        grid.set_vexpand(True)

        for index, (key, title, color, max_value) in enumerate(STAT_SPECS):
            card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
            card.add_css_class("card")
            head = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, spacing=6)
            name = Gtk.Label(label=title)
            name.add_css_class("chart-name")
            name.set_hexpand(True)
            name.set_halign(Gtk.Align.START)
            value = Gtk.Label(label="—")
            value.add_css_class("chart-value")
            value.set_halign(Gtk.Align.END)
            head.append(name)
            head.append(value)
            chart = MiniChart(color, max_value, width=260, height=58)
            card.append(head)
            card.append(chart)
            grid.attach(card, index % 3, index // 3, 1, 1)
            self.chart_values[key] = value
            self.charts[key] = chart
        outer.append(grid)

        self.background = LoadBackground()
        overlay = Gtk.Overlay()
        overlay.set_child(self.background)
        overlay.add_overlay(root)
        self.set_child(overlay)

        self.refresh()
        GLib.timeout_add(2000, self.refresh)
        self.connect("close-request", self._on_close_request)

    def _on_close_request(self, *_args):
        self.hide()
        return True

    def refresh(self, *_args):
        profile = read_profile()
        gpu = read_gpu()
        cpu_usage = self.cpu_usage.sample()
        cpu_freq = read_cpu_freq_mhz()
        cpu_temp = read_cpu_temp_c()
        mem = read_mem_usage_pct()

        values = {
            "load": gpu["util_pct"] if gpu else None,
            "cpu_usage": cpu_usage,
            "cpu_freq": cpu_freq,
            "gpu_freq": gpu["clock_mhz"] if gpu else None,
            "gpu_temp": gpu["temp_c"] if gpu else None,
            "cpu_temp": cpu_temp,
            "gpu_power": gpu["power_w"] if gpu else None,
            "vram": gpu["mem_used_mib"] if gpu else None,
            "mem": mem,
            "fan": read_fan_rpm(),
        }

        for key, _title, _color, _max in STAT_SPECS:
            value = values.get(key)
            history = self.histories[key]
            if value is not None:
                history.append(value)
                if len(history) > 30:
                    del history[:-30]
            self.charts[key].set_history(history)
            self.chart_values[key].set_text(self._format(key, value))

        for cls in ROOT_CLASSES.values():
            self.root.remove_css_class(cls)
        if profile in ROOT_CLASSES:
            self.root.add_css_class(ROOT_CLASSES[profile])
        load = values.get("load")
        self.background.set_state(profile, load if load is not None else 0.0)
        return True

    @staticmethod
    def _format(key, value):
        if value is None:
            return "—"
        if key == "cpu_freq":
            return f"{value / 1000:.2f} GHz"
        if key == "gpu_freq":
            return f"{value:.0f} MHz"
        if key in ("gpu_temp", "cpu_temp"):
            return f"{value:.0f} °C"
        if key == "gpu_power":
            return f"{value:.1f} W"
        if key == "vram":
            return f"{value:.0f} MiB"
        if key == "fan":
            return f"{value:.0f} RPM"
        if key in ("load", "cpu_usage", "mem"):
            return f"{value:.0f}%"
        return f"{value:.1f}"


class RedmiGControlApp(Gtk.Application):
    def __init__(self, hidden=False):
        super().__init__(application_id="io.github.aluoy.RedmiGControl")
        self.window = None
        self.stats_window = None
        self._hidden = hidden
        quit_action = Gio.SimpleAction.new("quit", None)
        quit_action.connect("activate", lambda *_: self.quit())
        self.add_action(quit_action)
        stats_action = Gio.SimpleAction.new("stats", None)
        stats_action.connect("activate", self._activate_stats)
        self.add_action(stats_action)

    def _activate_stats(self, *_args):
        if self.window is not None:
            self.window.open_stats()

    def do_activate(self):
        provider = Gtk.CssProvider()
        provider.load_from_data(CSS.encode("utf-8"))
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(),
            provider,
            Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION,
        )
        if self.window is None:
            self.window = MainWindow(self)
        if self._hidden:
            self._hidden = False
            self.hold()
            return
        self.window.present()


def main():
    parser = argparse.ArgumentParser(description="Redmi G performance control")
    parser.add_argument(
        "--status", action="store_true", help="print profile and GPU status"
    )
    parser.add_argument(
        "--set", choices=tuple(MODE_META), help="set platform profile and exit"
    )
    parser.add_argument(
        "--hidden", action="store_true", help="start in the background"
    )
    args = parser.parse_args()

    if args.status:
        profile = read_profile()
        gpu = read_gpu()
        print(f"platform_profile: {profile or 'not loaded'}")
        if gpu:
            print(
                "gpu_power: draw={} limit={} max={}".format(
                    gpu["draw"] or "—", gpu["limit"] or "—", gpu["max"] or "—"
                )
            )
            print(
                "gpu_thermal: temp={} sm={} util={} pstate={}".format(
                    gpu["temp"] or "—",
                    gpu["clock"] or "—",
                    gpu["util"] or "—",
                    gpu["pstate"] or "—",
                )
            )
        else:
            print("gpu: unavailable")
        return 0

    if args.set:
        result = set_profile_cli(args.set)
        if result.returncode != 0:
            message = (result.stderr or result.stdout or "unknown error").strip()
            print(f"failed: {message}", file=sys.stderr)
            return result.returncode
        print(f"platform_profile: {read_profile()}")
        return 0

    app = RedmiGControlApp(hidden=args.hidden)
    return app.run(sys.argv[:1])


if __name__ == "__main__":
    sys.exit(main())
