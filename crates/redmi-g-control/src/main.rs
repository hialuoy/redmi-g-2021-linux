// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! GTK4 control panel for Redmi G 2021 performance modes.

mod widgets;
mod windows;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{gio, glib, Application, CssProvider};
use redmi_g_core::{read_gpu, read_profile, set_profile, Mode};

use windows::{MainUi, StatsSlot};

const APP_ID: &str = "io.github.hialuoy.RedmiGControl";
const CSS: &str = include_str!("../../../assets/style.css");

struct AppState {
    main: RefCell<Option<Rc<MainUi>>>,
    stats: StatsSlot,
    hidden_first: Cell<bool>,
    css_loaded: Cell<bool>,
    hold: RefCell<Option<gio::ApplicationHoldGuard>>,
}

impl AppState {
    fn new(hidden: bool) -> Rc<Self> {
        Rc::new(Self {
            main: RefCell::new(None),
            stats: Rc::new(RefCell::new(None)),
            hidden_first: Cell::new(hidden),
            css_loaded: Cell::new(false),
            hold: RefCell::new(None),
        })
    }

    fn load_css(&self) {
        if self.css_loaded.replace(true) {
            return;
        }
        let provider = CssProvider::new();
        provider.load_from_data(CSS);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    }
}

fn ensure_indicator() {
    let path = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("redmi-g-indicator")))
        .filter(|path| path.exists())
        .unwrap_or_else(|| std::path::PathBuf::from("redmi-g-indicator"));
    let _ = std::process::Command::new(path).spawn();
}

fn format_power(value: Option<f64>) -> String {
    value
        .map(|value| format!("{value:.2} W"))
        .unwrap_or_else(|| "—".to_owned())
}

fn print_status() {
    let profile = read_profile().unwrap_or_else(|| "not loaded".to_owned());
    println!("platform_profile: {profile}");
    match read_gpu() {
        Some(gpu) => {
            println!(
                "gpu_power: draw={} limit={} max={}",
                format_power(gpu.power_draw_w),
                format_power(gpu.power_limit_w),
                format_power(gpu.power_max_w)
            );
            println!(
                "gpu_thermal: temp={} sm={} util={} pstate={}",
                gpu.temp_c
                    .map(|value| format!("{value:.0} °C"))
                    .unwrap_or_else(|| "—".to_owned()),
                gpu.sm_clock_mhz
                    .map(|value| format!("{value:.0} MHz"))
                    .unwrap_or_else(|| "—".to_owned()),
                gpu.util_pct
                    .map(|value| format!("{value:.0} %"))
                    .unwrap_or_else(|| "—".to_owned()),
                gpu.pstate.as_deref().unwrap_or("—")
            );
        }
        None => println!("gpu: unavailable"),
    }
}

fn parse_args() -> Result<(bool, bool, Option<Mode>), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut hidden = false;
    let mut status = false;
    let mut set_mode = None;
    let mut index = 0;

    while index < args.len() {
        let arg = &args[index];
        match arg.as_str() {
            "--hidden" => hidden = true,
            "--status" => status = true,
            "--set" => {
                index += 1;
                let Some(value) = args.get(index) else {
                    return Err("--set 需要一个模式：performance、balanced 或 low-power".to_owned());
                };
                let mode = Mode::from_slug(value).ok_or_else(|| format!("未知模式：{value}"))?;
                set_mode = Some(mode);
            }
            "--help" | "-h" => {
                println!(
                    "用法：redmi-g-control [--hidden] [--status] [--set <performance|balanced|low-power>]"
                );
                std::process::exit(0);
            }
            _ if arg.starts_with("--set=") => {
                let value = &arg["--set=".len()..];
                let mode = Mode::from_slug(value).ok_or_else(|| format!("未知模式：{value}"))?;
                set_mode = Some(mode);
            }
            other => return Err(format!("未知参数：{other}")),
        }
        index += 1;
    }
    Ok((hidden, status, set_mode))
}

fn run_app(hidden: bool) -> glib::ExitCode {
    // Cairo's software renderer keeps a visible 640x300 panel around ~65 MB
    // RSS instead of ~160 MB with the GL renderer. An explicit GSK_RENDERER
    // still wins for users who prefer GPU rendering.
    if std::env::var_os("GSK_RENDERER").is_none() {
        std::env::set_var("GSK_RENDERER", "cairo");
    }
    let app = Application::builder().application_id(APP_ID).build();
    let state = AppState::new(hidden);

    let quit_action = gio::SimpleAction::new("quit", None);
    {
        let app = app.clone();
        quit_action.connect_activate(move |_, _| app.quit());
    }
    app.add_action(&quit_action);

    let stats_action = gio::SimpleAction::new("stats", None);
    {
        let app = app.clone();
        let slot = Rc::clone(&state.stats);
        stats_action.connect_activate(move |_, _| {
            windows::open_stats(&app, &slot);
        });
    }
    app.add_action(&stats_action);

    {
        let state = Rc::clone(&state);
        app.connect_activate(move |app| {
            state.load_css();
            if state.hold.borrow().is_none() {
                let guard = app.hold();
                state.hold.replace(Some(guard));
            }
            ensure_indicator();
            if state.main.borrow().is_none() {
                let ui = MainUi::new(app, Rc::clone(&state.stats));
                state.main.replace(Some(ui));
            }
            if !state.hidden_first.replace(false) {
                if let Some(ui) = state.main.borrow().as_ref() {
                    ui.window.present();
                }
            }
        });
    }

    app.run_with_args(&["redmi-g-control"])
}

fn main() -> glib::ExitCode {
    let (hidden, status, set_mode) = match parse_args() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("redmi-g-control: {error}");
            return glib::ExitCode::FAILURE;
        }
    };

    if status {
        print_status();
        return glib::ExitCode::SUCCESS;
    }

    if let Some(mode) = set_mode {
        if let Err(error) = set_profile(mode) {
            eprintln!("failed: {error}");
            return glib::ExitCode::FAILURE;
        }
        println!(
            "platform_profile: {}",
            read_profile().unwrap_or_else(|| "not loaded".to_owned())
        );
        return glib::ExitCode::SUCCESS;
    }

    run_app(hidden)
}
