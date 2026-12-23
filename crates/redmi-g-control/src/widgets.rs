// SPDX-License-Identifier: LicenseRef-MITNC-1.0
//! Custom Cairo-drawn charts and the animated mode background.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::cairo;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{Align, Box, DrawingArea, Label, Orientation};
use redmi_g_core::{Mode, DEFAULT_COLOR};

const CHART_SLOTS: usize = 30;

struct ChartState {
    history: Vec<f64>,
    max: f64,
    color: (f64, f64, f64),
}

/// A compact line chart with the label and current value in its header.
pub struct Chart {
    pub card: Box,
    pub area: DrawingArea,
    pub value_label: Label,
    state: Rc<RefCell<ChartState>>,
}

impl Chart {
    pub fn new(title: &str, color: (f64, f64, f64), max: f64, width: i32, height: i32) -> Self {
        let head = Box::new(Orientation::Horizontal, 6);
        let name = Label::new(Some(title));
        name.add_css_class("chart-name");
        name.set_hexpand(true);
        name.set_halign(Align::Start);
        name.set_xalign(0.0);
        let value_label = Label::new(Some("—"));
        value_label.add_css_class("chart-value");
        value_label.set_halign(Align::End);
        value_label.set_xalign(1.0);
        head.append(&name);
        head.append(&value_label);

        let area = DrawingArea::new();
        area.set_content_width(width);
        area.set_content_height(height);
        area.set_hexpand(true);
        area.set_halign(Align::Fill);
        let state = Rc::new(RefCell::new(ChartState {
            history: Vec::new(),
            max,
            color,
        }));
        let draw_state = Rc::clone(&state);
        area.set_draw_func(move |_area, cr, w, h| {
            draw_chart(cr, w, h, &draw_state.borrow());
        });

        let card = Box::new(Orientation::Vertical, 2);
        card.append(&head);
        card.append(&area);
        Self {
            card,
            area,
            value_label,
            state,
        }
    }

    pub fn push(&self, value: Option<f64>) {
        if let Some(value) = value {
            let mut state = self.state.borrow_mut();
            state.history.push(value);
            if state.history.len() > CHART_SLOTS {
                let excess = state.history.len() - CHART_SLOTS;
                state.history.drain(..excess);
            }
        }
        self.area.queue_draw();
    }

    pub fn clear(&self) {
        self.state.borrow_mut().history.clear();
        self.area.queue_draw();
    }

    pub fn set_value(&self, value: &str) {
        self.value_label.set_text(value);
    }
}

#[allow(unused_must_use)]
fn draw_chart(cr: &cairo::Context, width: i32, height: i32, state: &ChartState) {
    let width = width as f64;
    let height = height as f64;

    cr.set_source_rgba(1.0, 1.0, 1.0, 0.035);
    cr.rectangle(0.0, 0.0, width, height);
    cr.fill();
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.07);
    cr.set_line_width(1.0);
    cr.move_to(0.0, height - 1.0);
    cr.line_to(width, height - 1.0);
    cr.stroke();

    let count = state.history.len();
    if count == 0 {
        return;
    }

    let offset = (CHART_SLOTS - count) as f64;
    let mut points = Vec::with_capacity(count);
    for (index, value) in state.history.iter().enumerate() {
        let x = (offset + index as f64) * width / (CHART_SLOTS - 1) as f64;
        let ratio = (value / state.max).clamp(0.0, 1.0);
        let y = height - 2.0 - ratio * (height - 4.0);
        points.push((x, y));
    }

    let (r, g, b) = state.color;
    let fill = cairo::LinearGradient::new(0.0, 0.0, 0.0, height);
    fill.add_color_stop_rgba(0.0, r, g, b, 0.24);
    fill.add_color_stop_rgba(1.0, r, g, b, 0.0);
    cr.set_source(&fill);
    cr.move_to(points[0].0, height);
    for (x, y) in &points {
        cr.line_to(*x, *y);
    }
    cr.line_to(points[count - 1].0, height);
    cr.close_path();
    cr.fill();

    cr.set_source_rgba(r, g, b, 1.0);
    cr.set_line_width(1.8);
    cr.move_to(points[0].0, points[0].1);
    for (x, y) in points.iter().skip(1) {
        cr.line_to(*x, *y);
    }
    cr.stroke();

    let (last_x, last_y) = points[count - 1];
    cr.set_source_rgba(r, g, b, 1.0);
    cr.arc(last_x, last_y, 2.2, 0.0, 2.0 * std::f64::consts::PI);
    cr.fill();
}

struct LoadState {
    mode: Option<Mode>,
    target: f64,
    load: f64,
    phase: f64,
    last: Instant,
    tick: Option<glib::SourceId>,
}

/// Mode-colored animated background whose glow follows the GPU load.
pub struct LoadBackground {
    pub area: DrawingArea,
    state: Rc<RefCell<LoadState>>,
}

impl LoadBackground {
    pub fn new() -> Self {
        let area = DrawingArea::new();
        area.set_hexpand(true);
        area.set_vexpand(true);
        area.set_can_target(false);
        let state = Rc::new(RefCell::new(LoadState {
            mode: None,
            target: 0.0,
            load: 0.0,
            phase: 0.0,
            last: Instant::now(),
            tick: None,
        }));
        let draw_state = Rc::clone(&state);
        area.set_draw_func(move |_area, cr, w, h| {
            draw_background(cr, w, h, &draw_state.borrow());
        });
        Self { area, state }
    }

    pub fn set_state(&self, mode: Option<Mode>, load: Option<f64>) {
        let target = load.unwrap_or(0.0);
        let should_start = {
            let mut state = self.state.borrow_mut();
            state.mode = mode;
            state.target = target;
            if target <= 1.0 && state.tick.is_none() {
                state.load = 0.0;
            }
            let start = target > 1.0 && state.tick.is_none();
            if start {
                state.last = Instant::now();
            }
            start
        };
        if should_start {
            self.start_timer();
        }
        self.area.queue_draw();
    }

    fn start_timer(&self) {
        if self.state.borrow().tick.is_some() {
            return;
        }
        let state = Rc::clone(&self.state);
        let area = self.area.clone();
        let id = glib::timeout_add_local(Duration::from_millis(16), move || {
            let now = Instant::now();
            let mut state = state.borrow_mut();
            let dt = now.duration_since(state.last).as_secs_f64().max(0.001);
            state.last = now;
            state.load += (state.target - state.load) * (dt * 3.0).min(1.0);
            state.phase += dt * (0.55 + state.load / 100.0 * 1.8);
            let done = state.target <= 1.0 && state.load < 0.5;
            if done {
                state.load = 0.0;
                state.tick = None;
            }
            drop(state);
            area.queue_draw();
            if done {
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
        self.state.borrow_mut().tick = Some(id);
    }
}

impl Default for LoadBackground {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(unused_must_use)]
fn draw_background(cr: &cairo::Context, width: i32, height: i32, state: &LoadState) {
    let width = width as f64;
    let height = height as f64;
    let radius = 15.0;
    cr.new_sub_path();
    cr.arc(
        width - radius,
        radius,
        radius,
        -std::f64::consts::FRAC_PI_2,
        0.0,
    );
    cr.arc(
        width - radius,
        height - radius,
        radius,
        0.0,
        std::f64::consts::FRAC_PI_2,
    );
    cr.arc(
        radius,
        height - radius,
        radius,
        std::f64::consts::FRAC_PI_2,
        std::f64::consts::PI,
    );
    cr.arc(
        radius,
        radius,
        radius,
        std::f64::consts::PI,
        3.0 * std::f64::consts::FRAC_PI_2,
    );
    cr.close_path();
    cr.clip();

    let base = state
        .mode
        .map(Mode::base_color)
        .unwrap_or((0.02, 0.04, 0.06));
    cr.set_source_rgb(base.0, base.1, base.2);
    cr.paint();

    if state.load <= 1.0 {
        return;
    }

    let intensity = (state.load / 100.0).min(1.0);
    let (r, g, b) = state.mode.map(Mode::color).unwrap_or(DEFAULT_COLOR);
    for index in 0..3 {
        let i = index as f64;
        let cx = width * (0.18 + 0.64 * (0.5 + 0.5 * (state.phase * 0.8 + i * 2.1).sin()));
        let cy = height * (0.20 + 0.60 * (0.5 + 0.5 * (state.phase * 0.6 + i * 1.7).cos()));
        let glow_radius = width.max(height) * (0.40 + i * 0.13);
        let gradient = cairo::RadialGradient::new(cx, cy, 0.0, cx, cy, glow_radius);
        gradient.add_color_stop_rgba(0.0, r, g, b, 0.16 * intensity);
        gradient.add_color_stop_rgba(0.5, r, g, b, 0.06 * intensity);
        gradient.add_color_stop_rgba(1.0, r, g, b, 0.0);
        cr.set_source(&gradient);
        cr.paint();
    }
}

struct ScanState {
    active: bool,
    start: Instant,
    color: (f64, f64, f64),
    tick: Option<glib::SourceId>,
}

/// A scan band that sweeps across the hero card while the mode changes.
pub struct ScanOverlay {
    pub area: DrawingArea,
    state: Rc<RefCell<ScanState>>,
}

impl ScanOverlay {
    pub fn new() -> Self {
        let area = DrawingArea::new();
        area.set_can_target(false);
        area.set_hexpand(true);
        area.set_vexpand(true);
        let state = Rc::new(RefCell::new(ScanState {
            active: false,
            start: Instant::now(),
            color: DEFAULT_COLOR,
            tick: None,
        }));
        let draw_state = Rc::clone(&state);
        area.set_draw_func(move |_area, cr, w, h| {
            draw_scan(cr, w, h, &draw_state.borrow());
        });
        Self { area, state }
    }

    pub fn start(&self, color: (f64, f64, f64)) {
        let should_start = {
            let mut state = self.state.borrow_mut();
            state.color = color;
            state.start = Instant::now();
            state.active = true;
            state.tick.is_none()
        };
        if should_start {
            self.start_timer();
        }
        self.area.queue_draw();
    }

    fn start_timer(&self) {
        if self.state.borrow().tick.is_some() {
            return;
        }
        let state = Rc::clone(&self.state);
        let area = self.area.clone();
        let id = glib::timeout_add_local(Duration::from_millis(16), move || {
            let mut state = state.borrow_mut();
            let elapsed = state.start.elapsed().as_secs_f64();
            if elapsed >= 0.75 {
                state.active = false;
                state.tick = None;
                drop(state);
                area.queue_draw();
                return glib::ControlFlow::Break;
            }
            drop(state);
            area.queue_draw();
            glib::ControlFlow::Continue
        });
        self.state.borrow_mut().tick = Some(id);
    }
}

impl Default for ScanOverlay {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(unused_must_use)]
fn draw_scan(cr: &cairo::Context, width: i32, height: i32, state: &ScanState) {
    if !state.active {
        return;
    }
    let width = width as f64;
    let height = height as f64;
    let progress = (state.start.elapsed().as_secs_f64() / 0.75).clamp(0.0, 1.0);
    let alpha = (std::f64::consts::PI * progress).sin() * 0.34;
    let x = -110.0 + (width + 220.0) * progress;
    let band_w = 180.0;
    let left = (x - band_w / 2.0).max(0.0);
    let right = (x + band_w / 2.0).min(width);
    if right <= left {
        return;
    }
    let (r, g, b) = state.color;
    let gradient = cairo::LinearGradient::new(x - band_w / 2.0, 0.0, x + band_w / 2.0, 0.0);
    gradient.add_color_stop_rgba(0.0, r, g, b, 0.0);
    gradient.add_color_stop_rgba(0.5, r, g, b, alpha);
    gradient.add_color_stop_rgba(1.0, r, g, b, 0.0);
    cr.set_source(&gradient);
    cr.rectangle(left, 0.0, right - left, height);
    cr.fill();

    cr.set_source_rgba(
        (r + 0.25).min(1.0),
        (g + 0.08).min(1.0),
        (b + 0.08).min(1.0),
        (alpha * 2.0).min(1.0),
    );
    cr.set_line_width(1.5);
    cr.move_to(x, 0.0);
    cr.line_to(x, height);
    cr.stroke();
}
