// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Main control window and the separate performance-statistics window.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use gtk4::{
    glib, Align, Application, ApplicationWindow, Box, Button, Grid, Image, Label, Orientation,
    Overlay, Stack, StackTransitionType, WindowHandle,
};
use redmi_g_core::telemetry::CpuUsage;
use redmi_g_core::{
    load_driver, read_cpu_freq_mhz, read_cpu_temp_c, read_fan_rpm, read_gpu, read_mem_usage_pct,
    read_mode, set_profile, Mode,
};

use crate::widgets::{Chart, LoadBackground, ScanOverlay};

const CHART_GPU_LOAD: (f64, f64, f64) = (0.094, 0.878, 1.0);
const CHART_CPU: (f64, f64, f64) = (1.0, 0.69, 0.13);
const CHART_GPU_FREQ: (f64, f64, f64) = (0.486, 0.361, 1.0);
const CHART_FAN: (f64, f64, f64) = (0.72, 0.90, 0.40);

type StatSpec = (&'static str, &'static str, (f64, f64, f64), f64);

const STAT_SPECS: [StatSpec; 10] = [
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
];

/// Weak enough for GTK signal closures; shared with the application's actions.
pub type StatsSlot = Rc<RefCell<Option<Rc<StatsUi>>>>;

fn header_button(icon_name: &str, tooltip: &str, extra_class: Option<&str>) -> Button {
    let button = Button::new();
    let image = Image::from_icon_name(icon_name);
    button.set_child(Some(&image));
    button.set_tooltip_text(Some(tooltip));
    button.add_css_class("window-control");
    if let Some(class) = extra_class {
        button.add_css_class(class);
    }
    button
}

fn icon_text_button(icon_name: &str, text: &str) -> Button {
    let button = Button::new();
    let row = Box::new(Orientation::Horizontal, 8);
    row.set_halign(Align::Center);
    let image = Image::from_icon_name(icon_name);
    image.set_pixel_size(18);
    image.set_halign(Align::Center);
    let label = Label::new(Some(text));
    label.add_css_class("mode-title");
    row.append(&image);
    row.append(&label);
    button.set_child(Some(&row));
    button
}

fn mode_child(icon_name: &str, title: &str) -> Box {
    let row = Box::new(Orientation::Horizontal, 10);
    row.set_valign(Align::Center);
    let icon = Image::from_icon_name(icon_name);
    icon.set_pixel_size(32);
    icon.add_css_class("hero-icon");
    let label = Label::new(Some(title));
    label.add_css_class("mode-big");
    label.set_halign(Align::Start);
    row.append(&icon);
    row.append(&label);
    row
}

fn clear_root_classes(root: &Box) {
    for mode in Mode::ALL {
        root.remove_css_class(mode.root_class());
    }
}

fn clear_hero_classes(hero: &Box) {
    for mode in Mode::ALL {
        hero.remove_css_class(mode.hero_class());
    }
}

fn format_percent(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.0}%"))
        .unwrap_or_else(|| "—".to_owned())
}

fn format_ghz(value: Option<f64>) -> String {
    value
        .map(|value| format!("{:.2} GHz", value / 1000.0))
        .unwrap_or_else(|| "—".to_owned())
}

fn format_mhz(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.0} MHz"))
        .unwrap_or_else(|| "—".to_owned())
}

fn format_stat(key: &str, value: Option<f64>) -> String {
    let Some(value) = value else {
        return "—".to_owned();
    };
    match key {
        "cpu_freq" => format!("{:.2} GHz", value / 1000.0),
        "gpu_freq" => format!("{value:.0} MHz"),
        "gpu_temp" | "cpu_temp" => format!("{value:.0} °C"),
        "gpu_power" => format!("{value:.1} W"),
        "vram" => format!("{value:.0} MiB"),
        "fan" => format!("{value:.0} RPM"),
        "load" | "cpu_usage" | "mem" => format!("{value:.0}%"),
        _ => format!("{value:.1}"),
    }
}

pub struct MainUi {
    pub window: ApplicationWindow,
    app: Application,
    stats_slot: StatsSlot,
    root: Box,
    hero: Box,
    mode_stack: Stack,
    mode_buttons: HashMap<Mode, Button>,
    charts: HashMap<&'static str, Chart>,
    current_profile: Cell<Option<Mode>>,
    background: LoadBackground,
    scan: ScanOverlay,
    status_label: Label,
    load_button: Button,
    stats_button: Button,
    refresh_button: Button,
}

impl MainUi {
    pub fn new(app: &Application, stats_slot: StatsSlot) -> Rc<Self> {
        let window = ApplicationWindow::builder()
            .application(app)
            .title("Redmi G 性能控制")
            .default_width(640)
            .default_height(300)
            .build();
        window.set_size_request(640, 300);
        window.set_decorated(false);
        window.set_icon_name(Some("redmi-g-control"));
        window.add_css_class("redmi-window");

        let header = Box::new(Orientation::Horizontal, 12);
        header.add_css_class("app-header");
        let brand = Box::new(Orientation::Horizontal, 12);
        let logo = Label::new(Some("G"));
        logo.add_css_class("logo");
        logo.set_size_request(42, 42);
        logo.set_valign(Align::Center);
        let title = Label::new(Some("Redmi G 2021"));
        title.add_css_class("brand-title");
        title.set_halign(Align::Start);
        brand.append(&logo);
        brand.append(&title);
        header.append(&brand);
        let spacer = Box::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        header.append(&spacer);

        let stats_button = Button::with_label("统计");
        stats_button.add_css_class("text-button");
        stats_button.set_tooltip_text(Some("打开性能统计窗口"));
        header.append(&stats_button);

        let refresh_button = Button::new();
        refresh_button.set_child(Some(&Image::from_icon_name("view-refresh-symbolic")));
        refresh_button.add_css_class("icon-button");
        refresh_button.set_tooltip_text(Some("刷新"));
        header.append(&refresh_button);

        let controls = Box::new(Orientation::Horizontal, 2);
        controls.set_valign(Align::Center);
        let minimize = header_button("window-minimize-symbolic", "最小化", None);
        let maximize = header_button("window-maximize-symbolic", "最大化", None);
        let close = header_button("window-close-symbolic", "关闭", Some("close-button"));
        {
            let window = window.clone();
            minimize.connect_clicked(move |_| window.minimize());
        }
        {
            let window = window.clone();
            maximize.connect_clicked(move |_| {
                if window.is_maximized() {
                    window.unmaximize();
                } else {
                    window.maximize();
                }
            });
        }
        {
            let window = window.clone();
            close.connect_clicked(move |_| window.close());
        }
        controls.append(&minimize);
        controls.append(&maximize);
        controls.append(&close);
        header.append(&controls);

        let handle = WindowHandle::new();
        handle.set_child(Some(&header));

        let root = Box::new(Orientation::Vertical, 0);
        root.add_css_class("app-root");
        root.append(&handle);

        let outer = Box::new(Orientation::Vertical, 15);
        outer.set_margin_top(10);
        outer.set_margin_bottom(14);
        outer.set_margin_start(20);
        outer.set_margin_end(20);
        root.append(&outer);

        let background = LoadBackground::new();
        let window_overlay = Overlay::new();
        window_overlay.set_child(Some(&background.area));
        window_overlay.add_overlay(&root);
        window.set_child(Some(&window_overlay));

        let hero = Box::new(Orientation::Horizontal, 16);
        hero.add_css_class("hero-card");

        let mode_stack = Stack::builder()
            .transition_type(StackTransitionType::SlideLeftRight)
            .transition_duration(280)
            .hhomogeneous(true)
            .vhomogeneous(true)
            .build();
        for mode in Mode::ALL {
            let child = mode_child(mode.icon_name(), mode.title());
            mode_stack.add_named(&child, Some(mode.profile()));
        }
        let offline = mode_child("dialog-warning-symbolic", "驱动未加载");
        mode_stack.add_named(&offline, Some("offline"));
        mode_stack.set_hexpand(true);
        mode_stack.set_valign(Align::Center);
        hero.append(&mode_stack);

        let chart_column = Box::new(Orientation::Vertical, 4);
        chart_column.set_valign(Align::Center);
        let mut charts = HashMap::new();
        for (key, title, color, max) in [
            ("load", "显卡负载", CHART_GPU_LOAD, 100.0),
            ("cpu", "CPU 频率", CHART_CPU, 5000.0),
            ("gpu", "GPU 频率", CHART_GPU_FREQ, 2500.0),
        ] {
            let chart = Chart::new(title, color, max, 150, 34);
            chart_column.append(&chart.card);
            charts.insert(key, chart);
        }
        hero.append(&chart_column);

        let mode_column = Box::new(Orientation::Vertical, 8);
        mode_column.set_valign(Align::Center);
        let mut mode_buttons = HashMap::new();
        for mode in Mode::ALL {
            let button = icon_text_button(mode.icon_name(), mode.short());
            button.add_css_class("mode-card");
            button.add_css_class(mode.button_class());
            mode_column.append(&button);
            mode_buttons.insert(mode, button);
        }
        hero.append(&mode_column);

        let scan = ScanOverlay::new();
        let hero_overlay = Overlay::new();
        hero_overlay.set_child(Some(&hero));
        hero_overlay.add_overlay(&scan.area);
        outer.append(&hero_overlay);

        let footer = Box::new(Orientation::Horizontal, 10);
        let status_label = Label::new(None);
        status_label.add_css_class("status");
        status_label.set_halign(Align::Start);
        status_label.set_hexpand(true);
        footer.append(&status_label);
        let load_button = Button::with_label("加载实验驱动");
        load_button.add_css_class("load-button");
        load_button.set_tooltip_text(Some("需要管理员授权"));
        load_button.set_visible(false);
        footer.append(&load_button);
        outer.append(&footer);

        window.connect_close_request(|window| {
            window.set_visible(false);
            glib::Propagation::Stop
        });

        let ui = Rc::new(Self {
            window,
            app: app.clone(),
            stats_slot,
            root,
            hero,
            mode_stack,
            mode_buttons,
            charts,
            current_profile: Cell::new(None),
            background,
            scan,
            status_label,
            load_button,
            stats_button,
            refresh_button,
        });
        ui.connect();
        ui.refresh();

        let weak = Rc::downgrade(&ui);
        glib::timeout_add_local(Duration::from_secs(2), move || {
            if let Some(ui) = weak.upgrade() {
                ui.refresh();
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });

        ui
    }

    fn connect(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.stats_button.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.open_stats();
            }
        });

        let weak = Rc::downgrade(self);
        self.refresh_button.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.refresh();
            }
        });

        let weak = Rc::downgrade(self);
        self.load_button.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.on_load_clicked();
            }
        });

        for mode in Mode::ALL {
            let Some(button) = self.mode_buttons.get(&mode) else {
                continue;
            };
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(ui) = weak.upgrade() {
                    ui.on_mode_clicked(mode);
                }
            });
        }
    }

    pub fn open_stats(&self) {
        open_stats(&self.app, &self.stats_slot);
    }

    fn on_mode_clicked(&self, mode: Mode) {
        self.scan.start(mode.color());
        self.status_label
            .set_text(&format!("正在切换到 {} …", mode.title()));
        match set_profile(mode) {
            Ok(()) => self
                .status_label
                .set_text(&format!("已切换到 {}", mode.title())),
            Err(error) => self.status_label.set_text(&format!("切换失败：{error}")),
        }
        self.refresh();
    }

    fn on_load_clicked(&self) {
        self.status_label
            .set_text("正在加载实验驱动（需要管理员授权）…");
        match load_driver() {
            Ok(()) => self.status_label.set_text("驱动已加载"),
            Err(error) => self.status_label.set_text(&format!("加载失败：{error}")),
        }
        self.refresh();
    }

    pub fn refresh(&self) {
        let profile = read_mode();
        clear_root_classes(&self.root);
        clear_hero_classes(&self.hero);

        let Some(mode) = profile else {
            self.current_profile.set(None);
            self.mode_stack.set_visible_child_name("offline");
            for button in self.mode_buttons.values() {
                button.set_sensitive(false);
                button.remove_css_class("active");
            }
            self.load_button.set_visible(true);
            for chart in self.charts.values() {
                chart.clear();
                chart.set_value("—");
            }
            self.background.set_state(None, Some(0.0));
            return;
        };

        if self.current_profile.get() != Some(mode) {
            if self.current_profile.get().is_some() {
                self.scan.start(mode.color());
            }
            self.current_profile.set(Some(mode));
        }

        self.mode_stack.set_visible_child_name(mode.profile());
        for (button_mode, button) in &self.mode_buttons {
            button.set_sensitive(true);
            if *button_mode == mode {
                button.add_css_class("active");
            } else {
                button.remove_css_class("active");
            }
        }
        self.load_button.set_visible(false);
        self.hero.add_css_class(mode.hero_class());
        self.root.add_css_class(mode.root_class());

        let gpu = read_gpu();
        let load = gpu.as_ref().and_then(|gpu| gpu.util_pct);
        let gpu_freq = gpu.as_ref().and_then(|gpu| gpu.sm_clock_mhz);
        let cpu = read_cpu_freq_mhz();

        if let Some(chart) = self.charts.get("load") {
            chart.push(load);
            chart.set_value(&format_percent(load));
        }
        if let Some(chart) = self.charts.get("cpu") {
            chart.push(cpu);
            chart.set_value(&format_ghz(cpu));
        }
        if let Some(chart) = self.charts.get("gpu") {
            chart.push(gpu_freq);
            chart.set_value(&format_mhz(gpu_freq));
        }
        self.background.set_state(Some(mode), load);
    }
}

pub struct StatsUi {
    pub window: ApplicationWindow,
    root: Box,
    charts: HashMap<&'static str, Chart>,
    cpu_usage: RefCell<CpuUsage>,
    current_profile: Cell<Option<Mode>>,
    background: LoadBackground,
    refresh_button: Button,
}

impl StatsUi {
    pub fn new(app: &Application) -> Rc<Self> {
        let window = ApplicationWindow::builder()
            .application(app)
            .title("性能统计")
            .default_width(1000)
            .default_height(540)
            .build();
        window.set_size_request(900, 480);
        window.set_decorated(false);
        window.set_icon_name(Some("redmi-g-control"));
        window.add_css_class("redmi-window");

        let header = Box::new(Orientation::Horizontal, 12);
        header.add_css_class("app-header");
        let brand = Box::new(Orientation::Horizontal, 12);
        let logo = Label::new(Some("G"));
        logo.add_css_class("logo");
        logo.set_size_request(42, 42);
        logo.set_valign(Align::Center);
        let title = Label::new(Some("性能统计"));
        title.add_css_class("brand-title");
        title.set_halign(Align::Start);
        brand.append(&logo);
        brand.append(&title);
        header.append(&brand);
        let spacer = Box::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        header.append(&spacer);

        let refresh_button = Button::new();
        refresh_button.set_child(Some(&Image::from_icon_name("view-refresh-symbolic")));
        refresh_button.add_css_class("icon-button");
        refresh_button.set_tooltip_text(Some("刷新"));
        header.append(&refresh_button);

        let close = header_button("window-close-symbolic", "关闭", Some("close-button"));
        {
            let window = window.clone();
            close.connect_clicked(move |_| window.close());
        }
        header.append(&close);

        let handle = WindowHandle::new();
        handle.set_child(Some(&header));

        let root = Box::new(Orientation::Vertical, 0);
        root.add_css_class("app-root");
        root.append(&handle);

        let outer = Box::new(Orientation::Vertical, 12);
        outer.set_margin_top(12);
        outer.set_margin_bottom(14);
        outer.set_margin_start(18);
        outer.set_margin_end(18);
        root.append(&outer);

        let grid = Grid::new();
        grid.set_column_spacing(12);
        grid.set_row_spacing(12);
        grid.set_column_homogeneous(true);
        grid.set_row_homogeneous(true);
        grid.set_hexpand(true);
        grid.set_vexpand(true);

        let mut charts = HashMap::new();
        for (index, (key, title, color, max)) in STAT_SPECS.iter().enumerate() {
            let chart = Chart::new(title, *color, *max, 260, 58);
            chart.card.add_css_class("card");
            chart.card.set_spacing(4);
            grid.attach(&chart.card, (index % 3) as i32, (index / 3) as i32, 1, 1);
            charts.insert(*key, chart);
        }
        outer.append(&grid);

        let background = LoadBackground::new();
        let overlay = Overlay::new();
        overlay.set_child(Some(&background.area));
        overlay.add_overlay(&root);
        window.set_child(Some(&overlay));

        window.connect_close_request(|window| {
            window.set_visible(false);
            glib::Propagation::Stop
        });

        let ui = Rc::new(Self {
            window,
            root,
            charts,
            cpu_usage: RefCell::new(CpuUsage::new()),
            current_profile: Cell::new(None),
            background,
            refresh_button,
        });
        ui.connect();
        ui.refresh();

        let weak = Rc::downgrade(&ui);
        glib::timeout_add_local(Duration::from_secs(2), move || {
            if let Some(ui) = weak.upgrade() {
                ui.refresh();
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });

        ui
    }

    fn connect(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.refresh_button.connect_clicked(move |_| {
            if let Some(ui) = weak.upgrade() {
                ui.refresh();
            }
        });
    }

    pub fn refresh(&self) {
        let profile = read_mode();
        let gpu = read_gpu();
        let cpu_usage = self.cpu_usage.borrow_mut().sample();
        let cpu_freq = read_cpu_freq_mhz();
        let cpu_temp = read_cpu_temp_c();
        let mem = read_mem_usage_pct();
        let fan = read_fan_rpm();

        let values = [
            gpu.as_ref().and_then(|gpu| gpu.util_pct),
            cpu_usage,
            cpu_freq,
            gpu.as_ref().and_then(|gpu| gpu.sm_clock_mhz),
            gpu.as_ref().and_then(|gpu| gpu.temp_c),
            cpu_temp,
            gpu.as_ref().and_then(|gpu| gpu.power_draw_w),
            gpu.as_ref().and_then(|gpu| gpu.mem_used_mib),
            mem,
            fan,
        ];

        for (spec, value) in STAT_SPECS.iter().zip(values) {
            if let Some(chart) = self.charts.get(spec.0) {
                chart.push(value);
                chart.set_value(&format_stat(spec.0, value));
            }
        }

        clear_root_classes(&self.root);
        if let Some(mode) = profile {
            self.root.add_css_class(mode.root_class());
        }
        self.current_profile.set(profile);
        let load = values[0];
        self.background.set_state(profile, load);
    }
}

/// Create or present the statistics window, sharing it between the main window
/// and the application's `stats` action.
pub fn open_stats(app: &Application, slot: &StatsSlot) {
    let existing = slot.borrow().as_ref().cloned();
    if let Some(stats) = existing {
        stats.window.present();
        return;
    }
    let stats = StatsUi::new(app);
    stats.window.present();
    *slot.borrow_mut() = Some(stats);
}
