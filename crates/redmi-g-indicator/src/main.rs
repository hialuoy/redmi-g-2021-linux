// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Ubuntu/GNOME top-bar indicator for the Redmi G 2021 performance modes.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::LazyLock;
use std::time::Duration;

use image::GenericImageView;
use ksni::blocking::TrayMethods;
use ksni::menu::{MenuItem, RadioGroup, RadioItem, StandardItem};
use ksni::{Category, Icon, Status, Tray};
use redmi_g_core::{read_mode, set_profile, Mode};

const APP_ID: &str = "io.github.hialuoy.RedmiGControl";
const APP_PATH: &str = "/io/github/hialuoy/RedmiGControl";
const PANEL_BINARY: &str = "redmi-g-control";

const ICON_PERFORMANCE: &[u8] = include_bytes!("../../../assets/icons/redmi-mode-performance.png");
const ICON_BALANCED: &[u8] = include_bytes!("../../../assets/icons/redmi-mode-balanced.png");
const ICON_LOW_POWER: &[u8] = include_bytes!("../../../assets/icons/redmi-mode-low-power.png");
const ICON_OFFLINE: &[u8] = include_bytes!("../../../assets/icons/redmi-mode-offline.png");

fn decode_icon(bytes: &[u8]) -> Icon {
    let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .expect("embedded tray icon must be valid PNG");
    let (width, height) = image.dimensions();
    let mut data = image.into_rgba8().into_vec();
    for pixel in data.as_chunks_mut::<4>().0 {
        // ksni expects ARGB32 in network byte order.
        pixel.rotate_right(1);
    }
    Icon {
        width: width as i32,
        height: height as i32,
        data,
    }
}

static PERFORMANCE_ICON: LazyLock<Icon> = LazyLock::new(|| decode_icon(ICON_PERFORMANCE));
static BALANCED_ICON: LazyLock<Icon> = LazyLock::new(|| decode_icon(ICON_BALANCED));
static LOW_POWER_ICON: LazyLock<Icon> = LazyLock::new(|| decode_icon(ICON_LOW_POWER));
static OFFLINE_ICON: LazyLock<Icon> = LazyLock::new(|| decode_icon(ICON_OFFLINE));

fn acquire_single_instance() -> Option<File> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let uid = std::fs::metadata("/proc/self").ok()?.uid();
    let path = if dir.as_path() == std::path::Path::new("/tmp") {
        dir.join(format!("redmi-g-indicator-{uid}.lock"))
    } else {
        dir.join("redmi-g-indicator.lock")
    };
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
}

fn panel_binary() -> std::path::PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join(PANEL_BINARY);
            if sibling.exists() {
                return sibling;
            }
        }
    }
    std::path::PathBuf::from(PANEL_BINARY)
}

fn spawn_panel() -> bool {
    Command::new(panel_binary()).spawn().is_ok()
}

fn app_connection() -> Option<zbus::blocking::Connection> {
    zbus::blocking::Connection::session().ok()
}

fn call_app_action(action: &str) -> bool {
    let Some(connection) = app_connection() else {
        return false;
    };
    let body = (
        action,
        Vec::<zbus::zvariant::Value<'static>>::new(),
        HashMap::<String, zbus::zvariant::Value<'static>>::new(),
    );
    connection
        .call_method(
            Some(APP_ID),
            APP_PATH,
            Some("org.gtk.Actions"),
            "Activate",
            &body,
        )
        .is_ok()
}

fn activate_app() -> bool {
    let Some(connection) = app_connection() else {
        return false;
    };
    let body = (HashMap::<String, zbus::zvariant::Value<'static>>::new(),);
    connection
        .call_method(
            Some(APP_ID),
            APP_PATH,
            Some("org.freedesktop.Application"),
            "Activate",
            &body,
        )
        .is_ok()
}

fn open_panel() {
    if !activate_app() {
        let _ = spawn_panel();
    }
}

fn open_stats() {
    if call_app_action("stats") {
        return;
    }
    if spawn_panel() {
        for _ in 0..6 {
            std::thread::sleep(Duration::from_millis(300));
            if call_app_action("stats") {
                break;
            }
        }
    }
}

fn quit_all() {
    let _ = call_app_action("quit");
    std::process::exit(0);
}

fn switch_mode(mode: Mode) {
    // Do not block the tray service; the poll loop updates the real state.
    std::thread::spawn(move || {
        let _ = set_profile(mode);
    });
}

fn mode_icon(mode: Option<Mode>) -> Icon {
    match mode {
        Some(Mode::Performance) => PERFORMANCE_ICON.clone(),
        Some(Mode::Balanced) => BALANCED_ICON.clone(),
        Some(Mode::LowPower) => LOW_POWER_ICON.clone(),
        None => OFFLINE_ICON.clone(),
    }
}

#[derive(Debug)]
struct RedmiTray {
    current: Option<Mode>,
}

impl Tray for RedmiTray {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "redmi-g-performance".to_owned()
    }

    fn title(&self) -> String {
        "Redmi G 性能模式".to_owned()
    }

    fn category(&self) -> Category {
        Category::SystemServices
    }

    fn status(&self) -> Status {
        Status::Active
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![mode_icon(self.current)]
    }

    fn x_ayatana_label(&self) -> String {
        self.current
            .map(|mode| mode.short().to_owned())
            .unwrap_or_else(|| "未加载".to_owned())
    }

    fn x_ayatana_label_guide(&self) -> String {
        "极速".to_owned()
    }

    fn icon_accessible_desc(&self) -> String {
        self.current
            .map(|mode| format!("Redmi G {}", mode.title()))
            .unwrap_or_else(|| "Redmi G 性能模式未加载".to_owned())
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: "Redmi G 性能模式".to_owned(),
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
        ];

        if let Some(current) = self.current {
            let selected = Mode::ALL
                .iter()
                .position(|mode| *mode == current)
                .unwrap_or(0);
            items.push(
                RadioGroup {
                    selected,
                    select: Box::new(|tray: &mut Self, index: usize| {
                        if let Some(mode) = Mode::ALL.get(index).copied() {
                            tray.current = Some(mode);
                            switch_mode(mode);
                        }
                    }),
                    options: Mode::ALL
                        .iter()
                        .map(|mode| RadioItem {
                            label: mode.short().to_owned(),
                            ..Default::default()
                        })
                        .collect(),
                }
                .into(),
            );
        } else {
            items.push(
                StandardItem {
                    label: "模式未加载".to_owned(),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
            );
        }

        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "打开性能统计".to_owned(),
                activate: Box::new(|_tray: &mut Self| open_stats()),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: "打开控制面板".to_owned(),
                activate: Box::new(|_tray: &mut Self| open_panel()),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: "退出控制程序".to_owned(),
                icon_name: "application-exit".to_owned(),
                activate: Box::new(|_tray: &mut Self| quit_all()),
                ..Default::default()
            }
            .into(),
        );
        items
    }
}

fn main() {
    let _single_instance = match acquire_single_instance() {
        Some(lock) => lock,
        None => return,
    };
    let tray = RedmiTray {
        current: read_mode(),
    };
    let handle = match tray.assume_sni_available(true).spawn() {
        Ok(handle) => handle,
        Err(error) => {
            eprintln!("无法注册顶部栏指示器: {error}");
            std::process::exit(1);
        }
    };

    loop {
        std::thread::sleep(Duration::from_secs(2));
        if handle.is_closed() {
            break;
        }
        let current = read_mode();
        handle.update(|tray: &mut RedmiTray| {
            tray.current = current;
        });
    }
}
