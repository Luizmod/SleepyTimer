#![windows_subsystem = "windows"]

mod shutdown;

use eframe::egui::{self, Color32, FontId, RichText, Stroke, Vec2, vec2};
use shutdown::{Operation, Schedule};
use std::{
    fs, io,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, SystemTime},
};

struct Palette {
    name: &'static str,
    background: Color32,
    panel: Color32,
    accent: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const CLOCK_FONT: &str = "DSEG7 Classic";
const TIME_FIELD_WIDTH: f32 = 110.;
const CLOCK_ARROW_HEIGHT: f32 = 24.;
const CLOCK_FIELD_GAP: f32 = 2.;

#[derive(Clone, Copy)]
struct ClockStyle {
    scale: f32,
    accent: Color32,
    digit_size: f32,
}

impl ClockStyle {
    fn font(self) -> FontId {
        FontId::new(
            self.digit_size * self.scale,
            egui::FontFamily::Name(CLOCK_FONT.into()),
        )
    }
}

const THEMES: [Palette; 4] = [
    Palette {
        name: "Medianoche",
        background: rgb(21, 24, 35),
        panel: rgb(36, 40, 58),
        accent: rgb(191, 180, 255),
    },
    Palette {
        name: "Bosque",
        background: rgb(16, 31, 26),
        panel: rgb(32, 52, 43),
        accent: rgb(159, 222, 174),
    },
    Palette {
        name: "Arcilla",
        background: rgb(36, 25, 24),
        panel: rgb(59, 40, 37),
        accent: rgb(255, 184, 151),
    },
    Palette {
        name: "Océano",
        background: rgb(18, 29, 43),
        panel: rgb(32, 49, 69),
        accent: rgb(153, 209, 255),
    },
];

fn preference_file(name: &str) -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("SleepyTimer")
            .join(name),
    )
}

fn save_preference(name: &str, value: &str) {
    if let Some(path) = preference_file(name)
        && let Some(dir) = path.parent()
    {
        let _ = fs::create_dir_all(dir).and_then(|_| fs::write(path.clone(), value));
    }
}

struct TaskRequest {
    operation: Operation,
    result: Receiver<io::Result<Option<Schedule>>>,
}

struct App {
    hours: String,
    minutes: String,
    theme: usize,
    round: bool,
    schedule: Option<Schedule>,
    request: Option<TaskRequest>,
    status: String,
}

impl Default for App {
    fn default() -> Self {
        let theme = preference_file("tema")
            .and_then(|path| fs::read_to_string(path).ok())
            .and_then(|name| THEMES.iter().position(|p| p.name == name))
            .unwrap_or(0);
        Self {
            hours: "0".into(),
            minutes: "30".into(),
            theme,
            round: preference_file("forma")
                .and_then(|path| fs::read_to_string(path).ok())
                .is_some_and(|shape| shape == "redondo"),
            schedule: None,
            request: None,
            status: String::new(),
        }
    }
}

impl App {
    fn request_task(&mut self, ctx: &egui::Context, operation: Operation) {
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(operation.run());
            ctx.request_repaint();
        });
        self.request = Some(TaskRequest {
            operation,
            result: receive,
        });
        self.status.clear();
    }

    fn apply_task_result(&mut self) {
        let Some(request) = &self.request else { return };
        let result = match request.result.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(io::Error::other("La consulta se interrumpió.")),
        };
        let operation = request.operation;
        self.request = None;
        match result {
            Ok(schedule) => {
                self.schedule = schedule;
                if schedule.is_none() && matches!(operation, Operation::Cancel(_)) {
                    self.status = "El apagado de SleepyTimer ya no está programado.".into();
                }
            }
            Err(error) => {
                let action = match operation {
                    Operation::Read => "consultar el temporizador",
                    Operation::Start(_) => "programar el apagado",
                    Operation::Cancel(_) => "cancelar el apagado",
                };
                self.status = format!("No se pudo {action}. {error}");
            }
        }
    }

    fn set_theme(&mut self, index: usize) {
        self.theme = index;
        save_preference("tema", THEMES[index].name);
    }

    fn duration(&self) -> u32 {
        time_value(&self.hours, 99) * 3600 + time_value(&self.minutes, 59) * 60
    }

    fn theme_picker(&mut self, ui: &mut egui::Ui, accent: Color32) {
        let popup_id = ui.make_persistent_id("themes");
        let open = ui.memory(|memory| memory.is_popup_open(popup_id));
        let response = ui
            .add_sized([36., 36.], egui::Button::new("").frame(false))
            .on_hover_text("Temas");
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::Button, true, open, "Temas")
        });
        let center = response.rect.center();
        let painter = ui.painter();
        let icon_color = if open || response.hovered() || response.has_focus() {
            ui.visuals().text_color()
        } else {
            accent
        };
        let outline = [
            (-8., 6.),
            (-10., 2.),
            (-9., -4.),
            (-5., -8.),
            (1., -10.),
            (7., -8.),
            (10., -4.),
            (9., 0.),
            (6., 2.),
            (3., 2.),
            (2., 4.),
            (3., 7.),
            (1., 9.),
            (-4., 9.),
            (-8., 6.),
        ];
        painter.add(egui::Shape::line(
            outline.map(|(x, y)| center + vec2(x, y)).to_vec(),
            Stroke::new(1.6_f32, icon_color),
        ));
        for (x, y) in [(-5., 3.), (-5., -2.), (-1., -5.), (4., -5.)] {
            painter.circle_filled(center + vec2(x, y), 1.35, icon_color);
        }
        if response.clicked() {
            ui.memory_mut(|memory| memory.toggle_popup(popup_id));
        }
        const SWATCH_SIZE: f32 = 38.;
        const SWATCH_GAP: f32 = 8.;
        let popup_width = 116. + egui::Frame::popup(ui.style()).total_margin().sum().x;
        let mut anchor = response.clone();
        anchor.rect.min.x = response.rect.right() - popup_width;
        let selected = egui::popup::popup_below_widget(
            ui,
            popup_id,
            &anchor,
            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                let mut selected = None;
                egui::Grid::new("theme_swatches")
                    .spacing([SWATCH_GAP, SWATCH_GAP])
                    .show(ui, |ui| {
                        for (index, theme) in THEMES.iter().enumerate() {
                            let active = index == self.theme;
                            let swatch = ui.add_sized(
                                [SWATCH_SIZE, SWATCH_SIZE],
                                egui::Button::new("")
                                    .fill(theme.accent)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(8),
                            );
                            swatch.widget_info(|| {
                                egui::WidgetInfo::selected(
                                    egui::WidgetType::Button,
                                    true,
                                    active,
                                    theme.name,
                                )
                            });
                            if active || swatch.hovered() || swatch.has_focus() {
                                ui.painter().rect_stroke(
                                    swatch.rect,
                                    8,
                                    Stroke::new(2.0_f32, ui.visuals().text_color()),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if active {
                                let center = swatch.rect.center();
                                ui.painter().add(egui::Shape::line(
                                    vec![
                                        center + vec2(-6., 0.),
                                        center + vec2(-2., 4.),
                                        center + vec2(6., -4.),
                                    ],
                                    Stroke::new(2.0_f32, theme.background),
                                ));
                            }
                            if swatch.clicked() {
                                selected = Some(index);
                            }
                            if index % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
                ui.separator();
                let mut shape = None;
                for (round, label) in [(false, "Rectangular"), (true, "Redondo")] {
                    if ui.selectable_label(self.round == round, label).clicked() {
                        shape = Some(round);
                    }
                }
                (selected, shape)
            },
        );
        if let Some((theme, shape)) = selected
            && (theme.is_some() || shape.is_some())
        {
            if let Some(index) = theme {
                self.set_theme(index);
            }
            if let Some(round) = shape {
                self.round = round;
                save_preference("forma", if round { "redondo" } else { "rectangular" });
            }
            ui.memory_mut(|memory| memory.close_popup());
            response.request_focus();
            ui.ctx().request_repaint();
        }
    }
}

fn time_value(text: &str, max: u32) -> u32 {
    text.parse::<u32>().unwrap_or(0).min(max)
}

fn format_time_field(number: u64, max: u32) -> String {
    if max == 59 {
        format!("{number:02}")
    } else {
        number.to_string()
    }
}

fn step_time(value: u32, max: u32, up: bool) -> u32 {
    if up {
        (value + 1).min(max)
    } else {
        value.saturating_sub(1)
    }
}

fn time_arrow(
    ui: &mut egui::Ui,
    value: &mut String,
    max: u32,
    unit: &str,
    up: bool,
    clock: ClockStyle,
) {
    let current = time_value(value, max);
    let next = step_time(current, max, up);
    let can_change = current != next;
    let action = if up { "Aumentar" } else { "Reducir" };
    let label = format!("{action} {} en 1", unit.to_lowercase());
    let width = ui.available_width();
    let arrow = ui
        .add_enabled_ui(can_change, |ui| {
            ui.add_sized(
                vec2(width, CLOCK_ARROW_HEIGHT * clock.scale),
                egui::Button::new("").frame(false),
            )
        })
        .inner;
    arrow.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, can_change, &label));

    // DSEG's visible digits sit above the midpoint of their text row.
    let center = arrow.rect.center() - vec2(0., 3. * clock.scale);
    if arrow.hovered() || arrow.has_focus() {
        ui.painter().rect_filled(
            egui::Rect::from_center_size(
                center,
                vec2(width.min(72. * clock.scale), 22. * clock.scale),
            ),
            (5. * clock.scale).min(24.) as u8,
            clock.accent.gamma_multiply(0.15),
        );
    }
    let direction = if up { -1. } else { 1. };
    let color = if can_change {
        clock.accent
    } else {
        clock.accent.gamma_multiply(0.38)
    };
    ui.painter().add(egui::Shape::line(
        vec![
            center + vec2(-14., -4.5 * direction) * clock.scale,
            center + vec2(0., 4.5 * direction) * clock.scale,
            center + vec2(14., -4.5 * direction) * clock.scale,
        ],
        Stroke::new(2.2 * clock.scale, color),
    ));
    if arrow.on_hover_text(label).clicked() {
        *value = format_time_field(next.into(), max);
    }
}

fn time_field(
    ui: &mut egui::Ui,
    unit: &str,
    value: &mut String,
    max: u32,
    display: Option<u64>,
    clock: ClockStyle,
    field_width: f32,
) {
    ui.allocate_ui_with_layout(
        vec2(field_width, 0.),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.y = CLOCK_FIELD_GAP * clock.scale;
            if let Some(number) = display {
                ui.allocate_space(vec2(0., CLOCK_ARROW_HEIGHT * clock.scale));
                ui.label(
                    RichText::new(format_time_field(number, max))
                        .font(clock.font())
                        .color(clock.accent),
                );
                ui.allocate_space(vec2(0., CLOCK_ARROW_HEIGHT * clock.scale));
            } else {
                time_arrow(ui, value, max, unit, true, clock);
                let output = egui::TextEdit::singleline(value)
                    .id_salt(unit)
                    .font(clock.font())
                    .text_color(clock.accent)
                    .horizontal_align(egui::Align::Center)
                    .desired_width(field_width)
                    .margin(egui::Margin::ZERO)
                    .char_limit(2)
                    .frame(false)
                    .show(ui);
                let response = output.response;
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, true, unit)
                });
                value.retain(|character| character.is_ascii_digit());
                if response.gained_focus() {
                    let mut state = output.state;
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(value.len()),
                        )));
                    state.store(ui.ctx(), response.id);
                }
                if !response.has_focus() {
                    *value = format_time_field(time_value(value, max).into(), max);
                }
                response.on_hover_text(format!("Escribir {}", unit.to_lowercase()));
                time_arrow(ui, value, max, unit, false, clock);
            }
            ui.label(RichText::new(unit).size(13. * clock.scale));
        },
    );
}

impl App {
    fn clock_controls(&mut self, ui: &mut egui::Ui, display: Option<u64>, clock: ClockStyle) {
        let scale = clock.scale;
        let (colon_width, digit_width) = ui.fonts(|fonts| {
            (
                fonts.glyph_width(&clock.font(), ':'),
                fonts.glyph_width(&clock.font(), '0'),
            )
        });
        let single_hour_digit = display.map_or(self.hours.len() < 2, |minutes| minutes < 600);
        let minute_width = (TIME_FIELD_WIDTH * scale).max(2. * digit_width + 2. * scale);
        let hour_width = if single_hour_digit {
            minute_width - digit_width
        } else {
            minute_width
        };
        let width = hour_width + minute_width + colon_width + 2. * ui.spacing().item_spacing.x;
        ui.allocate_ui_with_layout(
            vec2(width, 0.),
            egui::Layout::left_to_right(egui::Align::Min),
            |ui| {
                time_field(
                    ui,
                    "Horas",
                    &mut self.hours,
                    99,
                    display.map(|m| m / 60),
                    clock,
                    hour_width,
                );
                ui.vertical(|ui| {
                    ui.add_space((CLOCK_ARROW_HEIGHT + CLOCK_FIELD_GAP) * scale);
                    ui.label(RichText::new(":").font(clock.font()).color(clock.accent));
                });
                time_field(
                    ui,
                    "Minutos",
                    &mut self.minutes,
                    59,
                    display.map(|m| m % 60),
                    clock,
                    minute_width,
                );
            },
        );
    }

    fn round_clock(
        &mut self,
        ui: &mut egui::Ui,
        display: Option<u64>,
        fraction: f32,
        clock: ClockStyle,
        palette: &Palette,
    ) {
        let diameter = 192. * clock.scale;
        let (face, response) = ui.allocate_exact_size(Vec2::splat(diameter), egui::Sense::hover());
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(
                egui::WidgetType::ProgressIndicator,
                true,
                "Tiempo restante",
            );
            info.value = Some((f64::from(fraction) * 100.).floor());
            info
        });
        let center = face.center();
        let painter = ui.painter();
        painter.circle_filled(center, diameter / 2., palette.panel);
        let radius = diameter / 2. - 11. * clock.scale;
        let thickness = 5. * clock.scale;
        painter.circle_stroke(
            center,
            radius,
            Stroke::new(thickness, clock.accent.gamma_multiply(0.24)),
        );
        if fraction > 0. {
            let steps = (96. * fraction).ceil() as usize;
            let arc: Vec<_> = (0..=steps)
                .map(|step| {
                    let angle = std::f32::consts::TAU * fraction * step as f32 / steps as f32
                        - std::f32::consts::FRAC_PI_2;
                    center + Vec2::angled(angle) * radius
                })
                .collect();
            for point in [arc[0], arc[steps]] {
                painter.circle_filled(point, thickness / 2., clock.accent);
            }
            painter.add(egui::Shape::line(arc, Stroke::new(thickness, clock.accent)));
        }
        let inner_clock = ClockStyle {
            scale: 0.68 * clock.scale,
            digit_size: 64.,
            ..clock
        };
        let clock_height = ui.fonts(|fonts| {
            fonts.row_height(&inner_clock.font())
                + fonts.row_height(&FontId::proportional(13. * inner_clock.scale))
        }) + (2. * CLOCK_ARROW_HEIGHT + 3. * CLOCK_FIELD_GAP)
            * inner_clock.scale;
        let rect = face.translate(vec2(0., (diameter - clock_height) / 2.));
        let mut controls = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("round_clock")
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        controls.spacing_mut().item_spacing.x = 8. * inner_clock.scale;
        self.clock_controls(&mut controls, display, inner_clock);
    }
}

fn countdown_bar(ui: &mut egui::Ui, fraction: f32, clock: ClockStyle) {
    const SEGMENTS: usize = 16;
    let gap = 3. * clock.scale;
    let bevel = 1.5 * clock.scale;
    let accent = clock.accent;
    let (bar, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), 4. * clock.scale),
        egui::Sense::hover(),
    );
    response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, "Tiempo restante");
        info.value = Some((f64::from(fraction) * 100.).floor());
        info
    });
    let segment_width = (bar.width() - (SEGMENTS - 1) as f32 * gap) / SEGMENTS as f32;
    let fill_right = bar.left() + bar.width() * fraction;
    let dimmed = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 48);
    let painter = ui.painter();
    for index in 0..SEGMENTS {
        let left = bar.left() + index as f32 * (segment_width + gap);
        let right = left + segment_width;
        let vertices = vec![
            egui::pos2(left, bar.center().y),
            egui::pos2(left + bevel, bar.top()),
            egui::pos2(right - bevel, bar.top()),
            egui::pos2(right, bar.center().y),
            egui::pos2(right - bevel, bar.bottom()),
            egui::pos2(left + bevel, bar.bottom()),
        ];
        if fill_right >= right {
            painter.add(egui::Shape::convex_polygon(vertices, accent, Stroke::NONE));
        } else {
            painter.add(egui::Shape::convex_polygon(
                vertices.clone(),
                dimmed,
                Stroke::NONE,
            ));
            if fill_right > left {
                let mut clip = ui.clip_rect();
                clip.max.x = clip.max.x.min(fill_right);
                painter
                    .with_clip_rect(clip)
                    .add(egui::Shape::convex_polygon(vertices, accent, Stroke::NONE));
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.apply_task_result();
        let now = SystemTime::now();
        if self
            .schedule
            .is_some_and(|schedule| schedule.remaining(now) == 0)
        {
            self.schedule = None;
            if self.request.is_none() {
                self.status = "Llegó la hora programada del apagado.".into();
            }
        }
        let left = self.schedule.map(|schedule| schedule.remaining(now));
        let running = left.is_some();
        if running {
            ctx.request_repaint_after(Duration::from_millis(if self.round { 100 } else { 250 }));
        }
        let palette = &THEMES[self.theme];
        let accent = palette.accent;
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = palette.background;
        visuals.widgets.inactive.weak_bg_fill = palette.panel;
        visuals.widgets.inactive.bg_fill = palette.panel;
        visuals.window_fill = palette.panel;
        visuals.selection.bg_fill = palette.accent.gamma_multiply(0.32);
        visuals.selection.stroke = Stroke::new(1.0_f32, accent);
        visuals.override_text_color = Some(rgb(239, 238, 244));
        ctx.set_visuals(visuals);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(palette.background).inner_margin(26))
            .show(ctx, |ui| {
                let width_scale = ui.available_width() / 388.;
                let status_height = if self.status.is_empty() { 0. } else { 30. };
                let controls_height = 136. + (width_scale - 1.).clamp(0., 3.) * 6. + status_height;
                let scale = width_scale
                    .min((ui.available_height() - controls_height) / 194.)
                    .max(0.70);
                let clock = ClockStyle {
                    scale,
                    accent,
                    digit_size: 68.,
                };
                ui.spacing_mut().item_spacing = Vec2::new(8., 8.);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(30.), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 12., accent);
                    ui.painter().circle_filled(
                        rect.center() + Vec2::new(5., -5.),
                        10.,
                        palette.background,
                    );
                    ui.label(RichText::new("SleepyTimer").size(23.).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.theme_picker(ui, accent);
                    });
                });
                ui.add_space(8.);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if left.is_some_and(|seconds| seconds < 60) {
                            "El equipo se apagará en menos de un minuto"
                        } else if running {
                            "El equipo se apagará en"
                        } else {
                            "Temporizador de apagado"
                        })
                        .size((16. * scale).clamp(15., 26.)),
                    );
                });
                let display = self.schedule.zip(left).map(|(schedule, seconds)| {
                    seconds.min(u64::from(schedule.duration)).div_ceil(60)
                });
                let fraction = self.schedule.map_or(0., |schedule| {
                    let seconds = if self.round {
                        schedule.remaining_duration(now).as_secs_f32()
                    } else {
                        schedule.remaining(now) as f32
                    };
                    (seconds / schedule.duration as f32).min(1.)
                });
                if self.round {
                    ui.vertical_centered(|ui| {
                        self.round_clock(ui, display, fraction, clock, palette)
                    });
                } else {
                    ui.vertical_centered(|ui| {
                        let width = (306. * scale).min(ui.available_width());
                        ui.allocate_ui_with_layout(
                            vec2(width, 0.),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                egui::Frame::new()
                                    .fill(palette.panel)
                                    .corner_radius(16)
                                    .inner_margin(egui::Margin::symmetric(
                                        (18. * scale).min(96.) as i8,
                                        0,
                                    ))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.vertical_centered(|ui| {
                                            ui.spacing_mut().item_spacing = Vec2::splat(8. * scale);
                                            ui.add_space(22. * scale);
                                            self.clock_controls(ui, display, clock);
                                            let extra_digit_height = ui.fonts(|fonts| {
                                                let clock_font = clock.font();
                                                let former_font = FontId::new(
                                                    54. * scale,
                                                    clock_font.family.clone(),
                                                );
                                                fonts.row_height(&clock_font)
                                                    - fonts.row_height(&former_font)
                                            });
                                            ui.add_space(18. * scale - extra_digit_height);
                                            countdown_bar(ui, fraction, clock);
                                            ui.add_space(4. * scale);
                                        });
                                    });
                            },
                        );
                    });
                }
                ui.add_space(10.);
                let label = match self.request.as_ref().map(|request| request.operation) {
                    Some(Operation::Read) => "Consultando Windows…",
                    Some(Operation::Start(_)) => "Programando…",
                    Some(Operation::Cancel(_)) => "Cancelando…",
                    None if running => "Cancelar apagado",
                    None => "Programar apagado",
                };
                ui.add_enabled_ui(
                    self.request.is_none() && (running || self.duration() > 0),
                    |ui| {
                        if ui
                            .add_sized(
                                [ui.available_width(), 42.],
                                egui::Button::new(
                                    RichText::new(label)
                                        .strong()
                                        .size(16.)
                                        .color(palette.background),
                                )
                                .fill(accent)
                                .corner_radius(8),
                            )
                            .on_disabled_hover_text(if self.request.is_some() {
                                "Esperando al Programador de tareas de Windows."
                            } else {
                                "Elige una duración mayor que cero."
                            })
                            .clicked()
                        {
                            let operation = self
                                .schedule
                                .map_or(Operation::Start(self.duration()), |schedule| {
                                    Operation::Cancel(schedule.deadline)
                                });
                            self.request_task(ctx, operation);
                        }
                    },
                );
                if !self.status.is_empty() {
                    ui.label(&self.status);
                }
            });
    }
}

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/sleepytimer.png"))
        .expect("El icono de SleepyTimer incluido en el ejecutable debe ser un PNG válido.");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([440., 382.])
            .with_min_inner_size([390., 382.])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "SleepyTimer",
        options,
        Box::new(|creation| {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                CLOCK_FONT.into(),
                egui::FontData::from_static(include_bytes!(
                    "../assets/fonts/DSEG7Classic-Regular.ttf"
                ))
                .into(),
            );
            fonts.families.insert(
                egui::FontFamily::Name(CLOCK_FONT.into()),
                vec![CLOCK_FONT.into()],
            );
            creation.egui_ctx.set_fonts(fonts);
            let mut app = App::default();
            app.request_task(&creation.egui_ctx, Operation::Read);
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_editor_changes_one_unit_and_enforces_bounds() {
        assert_eq!(step_time(39, 59, true), 40);
        assert_eq!(step_time(40, 59, false), 39);
        assert_eq!(step_time(59, 59, true), 59);
        assert_eq!(step_time(98, 99, true), 99);
        assert_eq!(step_time(99, 99, true), 99);
        assert_eq!(step_time(0, 99, false), 0);
        assert_eq!(time_value("99", 59), 59);
        assert_eq!(time_value("", 59), 0);
    }

    #[test]
    fn formats_hours_without_padding_and_minutes_with_two_digits() {
        assert_eq!(format_time_field(0, 99), "0");
        assert_eq!(format_time_field(9, 99), "9");
        assert_eq!(format_time_field(10, 99), "10");
        assert_eq!(format_time_field(5, 59), "05");
    }
}
