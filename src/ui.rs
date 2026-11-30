use crate::events::{Event, Kind, TimelineData};
use crate::explanation;
use crate::{investigation, theme, windows};
use chrono::Local;
use eframe::egui::{self, Align, Button, Frame, Layout, RichText, ScrollArea, Ui};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

const THEME_APP: &str = "Windows Event Timeline";

#[derive(Clone, Copy, PartialEq, Eq)]
enum DetailTab {
    Explanation,
    Message,
    Xml,
}

pub struct Timeline {
    data: Option<TimelineData>,
    worker: Option<Receiver<Result<TimelineData, String>>>,
    error: Option<String>,
    anchor: Option<usize>,
    near_boot: bool,
    investigating: bool,
    boots: Vec<usize>,
    marked: BTreeSet<usize>,
    masked: bool,
    export_status: String,
    selected: Option<usize>,
    focus_events: bool,
    kind: Option<Kind>,
    search: String,
    detail_tab: DetailTab,
    live: bool,
}

impl Timeline {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::load(&cc.egui_ctx, THEME_APP);
        Self {
            data: None,
            worker: None,
            error: None,
            anchor: None,
            near_boot: false,
            investigating: false,
            boots: Vec::new(),
            marked: BTreeSet::new(),
            masked: true,
            export_status: String::new(),
            selected: None,
            focus_events: false,
            kind: None,
            search: String::new(),
            detail_tab: DetailTab::Explanation,
            live: true,
        }
    }

    fn start(&mut self, files: Vec<PathBuf>, ctx: &egui::Context) {
        if self.worker.is_some() {
            return;
        }
        self.live = files.is_empty();
        self.error = None;
        self.data = None;
        self.marked.clear();
        self.export_status.clear();
        let (tx, rx) = mpsc::channel();
        self.worker = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(windows::read(&files));
            ctx.request_repaint();
        });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Barracuda")
                    .size(23.0)
                    .strong()
                    .color(colors.accent_text),
            );
            ui.label(
                RichText::new("Windows Olay Zaman Çizelgesi")
                    .size(20.0)
                    .strong(),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("Görünüm", |ui| theme::picker(ui, THEME_APP, "Tema"));
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let ready = self.worker.is_none();
            if ui
                .add_enabled(
                    ready,
                    Button::new(RichText::new("Canlı günlükleri oku").color(colors.on_accent))
                        .fill(colors.accent),
                )
                .clicked()
            {
                self.start(Vec::new(), ui.ctx());
            }
            if ui
                .add_enabled(ready, Button::new(".evtx dosyalarını aç"))
                .clicked()
                && let Some(files) = rfd::FileDialog::new()
                    .add_filter("Windows Olay Günlüğü", &["evtx"])
                    .pick_files()
            {
                self.start(files, ui.ctx());
            }
            if !ready {
                ui.spinner();
                ui.label("Olaylar okunuyor…");
            } else if let Some(data) = &self.data {
                let scope = if self.live {
                    "Canlı · son 7 gün"
                } else {
                    "Dışa aktarılmış günlükler"
                };
                ui.label(
                    RichText::new(format!("{scope} · {} kaynak", data.opened)).color(colors.muted),
                );
            }
        });
    }

    fn filters(&mut self, ui: &mut Ui) {
        let Some(data) = &self.data else { return };
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(!self.near_boot && !self.investigating, "Tüm okunan olaylar")
                .clicked()
            {
                self.near_boot = false;
                self.investigating = false;
                self.focus_events = true;
            }
            if let Some(anchor) = self.anchor {
                if ui
                    .selectable_label(
                        self.near_boot && !self.investigating,
                        "Açılış çevresi · ±30 dk",
                    )
                    .clicked()
                {
                    self.near_boot = true;
                    self.investigating = false;
                    self.focus_events = true;
                }
                if ui
                    .selectable_value(
                        &mut self.investigating,
                        true,
                        "Bilgisayar neden yeniden başladı?",
                    )
                    .changed()
                {
                    self.focus_events = true;
                }
                egui::ComboBox::from_id_salt("boot-marker")
                    .selected_text(timestamp(&data.events[anchor]))
                    .show_ui(ui, |ui| {
                        for &index in self.boots.iter().rev() {
                            let event = &data.events[index];
                            let text =
                                format!("{} · {} · {}", timestamp(event), event.computer, event.id);
                            if ui
                                .selectable_value(&mut self.anchor, Some(index), text)
                                .changed()
                            {
                                self.near_boot = true;
                                self.focus_events = true;
                            }
                        }
                    });
            }
        });
        if self.investigating {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            self.focus_events |= ui
                .selectable_value(&mut self.kind, None, "Tüm türler")
                .changed();
            for kind in Kind::ALL {
                self.focus_events |= ui
                    .selectable_value(&mut self.kind, Some(kind), kind.label())
                    .changed();
            }
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .desired_width(f32::INFINITY)
                .hint_text("Olay kimliği, sağlayıcı, bilgisayar veya açıklama ara"),
        );
    }

    fn results(&mut self, ui: &mut Ui) {
        let Some(data) = &self.data else { return };
        let query = self.search.trim().to_lowercase();
        let rows: Vec<_> = if let (true, Some(anchor)) = (self.investigating, self.anchor) {
            let rows = investigation::evidence(data, &self.boots, anchor);
            ui.label(investigation::assessment(data, &rows, anchor));
            ui.label(
                "İlgili kayıtlar · en çok ±30 dk. Zaman yakınlığı tek başına neden göstermez.",
            );
            rows
        } else {
            data.events
                .iter()
                .enumerate()
                .filter(|(_, event)| {
                    (!self.near_boot || self.anchor.is_some_and(|anchor| data.near(event, anchor)))
                        && self.kind.is_none_or(|kind| kind == event.kind())
                        && (query.is_empty()
                            || event.id.to_string() == query
                            || [
                                &event.provider,
                                &event.computer,
                                &event.channel,
                                &event.message,
                            ]
                            .into_iter()
                            .any(|text| text.to_lowercase().contains(&query))
                            || explanation::for_event(event)
                                .is_some_and(|note| note.title.to_lowercase().contains(&query)))
                })
                .map(|(index, _)| index)
                .collect()
        };
        ui.horizontal_wrapped(|ui| {
            if ui.button("Görünenleri işaretle").clicked() {
                self.marked.extend(rows.iter().copied());
            }
            if ui.add_enabled(!self.marked.is_empty(), Button::new("İşaretleri temizle")).clicked() {
                self.marked.clear();
            }
            ui.checkbox(&mut self.masked, "Bilgisayar ve kullanıcı bilgilerini maskele")
                .on_hover_text("Maskeleme açıkken rapor, ham Windows mesajı yerine genel Türkçe açıklamayı kullanır.");
            if ui.add_enabled(!self.marked.is_empty(), Button::new(format!("HTML raporu kaydet ({})", self.marked.len()))).clicked()
                && let Some(path) = rfd::FileDialog::new().add_filter("HTML", &["html"]).set_file_name("windows-olay-raporu.html").save_file()
            {
                let marked: Vec<_> = self.marked.iter().copied().collect();
                self.export_status = match std::fs::write(&path, investigation::html(data, &marked, self.masked)) {
                    Ok(()) => format!("Rapor kaydedildi · {}", path.display()),
                    Err(error) => format!("Rapor kaydedilemedi · {error}"),
                };
            }
        });
        if !self.export_status.is_empty() {
            ui.label(&self.export_status);
        }
        let mut selected_row = self
            .selected
            .and_then(|index| rows.binary_search(&index).ok());
        if selected_row.is_none() {
            self.selected = self
                .anchor
                .filter(|index| rows.contains(index))
                .or_else(|| rows.last().copied());
            selected_row = self
                .selected
                .and_then(|index| rows.binary_search(&index).ok());
            self.detail_tab = DetailTab::Explanation;
        }
        let height = ui.available_height().max(220.0);
        ui.columns(2, |columns| {
            columns[0].set_min_height(height);
            columns[1].set_min_height(height);
            let list = columns[0]
                .add(
                    egui::Label::new(RichText::new(format!("Olaylar · {}", rows.len())).heading())
                        .sense(egui::Sense::focusable_noninteractive()),
                )
                .on_hover_text("Önceki veya sonraki olay için ↑ ve ↓ tuşlarını kullan.");
            if std::mem::take(&mut self.focus_events) {
                list.request_focus();
            }
            if rows.is_empty() {
                columns[0].label("Bu görünümde olay bulunamadı.");
            }
            let navigate_to = selected_row.and_then(|row| {
                if egui::Popup::is_any_open(columns[0].ctx())
                    || !columns[0].memory(|memory| memory.focused().is_none_or(|id| id == list.id))
                {
                    return None;
                }
                let next = navigate_events(&columns[0], row, rows.len());
                if next == row {
                    return None;
                }
                list.request_focus();
                self.selected = Some(rows[next]);
                self.detail_tab = DetailTab::Explanation;
                Some(next)
            });
            columns[0].memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    list.id,
                    egui::EventFilter {
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
            let row_height = 46.0;
            ScrollArea::vertical()
                .id_salt("timeline-rows")
                .max_height(height - 33.0)
                .auto_shrink([false, false])
                .show_rows(&mut columns[0], row_height, rows.len(), |ui, range| {
                    if let Some(row) = navigate_to {
                        // Virtualized rows may not have a widget until the list scrolls.
                        let stride = row_height + ui.spacing().item_spacing.y;
                        let y = ui.max_rect().top() + (row as f32 - range.start as f32) * stride;
                        let rect = egui::Rect::from_min_size(
                            egui::pos2(ui.max_rect().left(), y),
                            egui::vec2(ui.available_width(), row_height),
                        );
                        ui.scroll_to_rect(rect, None);
                    }
                    for row in range {
                        let index = rows[row];
                        let event = &data.events[index];
                        ui.horizontal(|ui| {
                            let mut marked = self.marked.contains(&index);
                            if ui
                                .checkbox(&mut marked, "")
                                .on_hover_text("HTML raporuna ekle")
                                .changed()
                            {
                                if marked {
                                    self.marked.insert(index);
                                } else {
                                    self.marked.remove(&index);
                                }
                            }
                            if event_row(ui, event, self.selected == Some(index), row_height) {
                                list.request_focus();
                                self.selected = Some(index);
                                self.detail_tab = DetailTab::Explanation;
                            }
                        });
                    }
                });
            Frame::new()
                .fill(theme::colors(columns[1].ctx()).surface)
                .inner_margin(12)
                .corner_radius(7)
                .show(&mut columns[1], |ui| {
                    ui.set_min_height((height - 24.0).max(0.0));
                    if let Some(index) = self.selected {
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            detail(ui, &data.events[index], &mut self.detail_tab, height - 24.0);
                        });
                    } else {
                        ui.label("Olay ayrıntısı için bir kayıt seç.");
                    }
                });
        });
    }
}

impl eframe::App for Timeline {
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let Some(worker) = &self.worker else { return };
        match worker.try_recv() {
            Ok(Ok(data)) => {
                self.worker = None;
                self.boots = investigation::boot_choices(&data);
                self.anchor = self.boots.last().copied();
                self.near_boot = self.anchor.is_some();
                self.investigating = false;
                self.selected = self.anchor;
                self.focus_events = true;
                self.kind = None;
                self.search.clear();
                self.detail_tab = DetailTab::Explanation;
                self.data = Some(data);
            }
            Ok(Err(error)) => {
                self.worker = None;
                self.error = Some(error);
            }
            Err(TryRecvError::Disconnected) => {
                self.worker = None;
                self.error = Some("Olay okuyucusu yanıt vermedi.".into());
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        Frame::central_panel(ui.style()).inner_margin(15).show(ui, |ui| {
            self.toolbar(ui);
            ui.separator();
            if let Some(error) = &self.error {
                ui.colored_label(theme::colors(ui.ctx()).error, error);
            }
            if let Some(data) = &self.data {
                if !data.warnings.is_empty() {
                    ui.collapsing(format!("Okuma notları · {}", data.warnings.len()), |ui| {
                        for warning in &data.warnings {
                            ui.colored_label(theme::colors(ui.ctx()).warning, warning);
                        }
                    });
                }
                self.filters(ui);
                ui.add_space(6.0);
                self.results(ui);
            } else if self.worker.is_none() && self.error.is_none() {
                ui.label("Bu bilgisayarın günlüklerini oku veya karşılaştırmak için System ve Application .evtx dosyalarını birlikte seç.");
            }
        });
    }
}

fn navigate_events(ui: &Ui, mut row: usize, row_count: usize) -> usize {
    ui.input_mut(|input| {
        input.events.retain(|event| {
            match event {
                egui::Event::Key {
                    key: egui::Key::ArrowUp,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.any() => {
                    row = row.saturating_sub(1);
                }
                egui::Event::Key {
                    key: egui::Key::ArrowDown,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.any() => {
                    row = (row + 1).min(row_count - 1);
                }
                _ => return true,
            }
            false
        });
    });
    row
}

fn timestamp(event: &Event) -> String {
    event
        .time
        .with_timezone(&Local)
        .format("%d.%m.%Y %H:%M:%S")
        .to_string()
}

fn event_row(ui: &mut Ui, event: &Event, selected: bool, height: f32) -> bool {
    let colors = theme::colors(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    let background = if selected || response.hovered() {
        colors.selected
    } else {
        colors.surface
    };
    painter.rect_filled(rect, 5, background);
    if selected || response.has_focus() {
        painter.rect_stroke(
            rect,
            5,
            egui::Stroke::new(1.0, colors.accent_text),
            egui::StrokeKind::Inside,
        );
    }
    let heading = format!(
        "{}   ·   {}   ·   Olay {}",
        timestamp(event),
        event.level_label(),
        event.id
    );
    let subtitle = if let Some(note) = explanation::for_event(event) {
        format!("{}   ·   {}", note.title, event.provider)
    } else {
        format!("{}   ·   {}", event.provider, event.kind().label())
    };
    let severity = match event.level {
        Some(1 | 2) => colors.error,
        Some(3) => colors.warning,
        _ => colors.text,
    };
    for (text, offset, color) in [(heading, 5.0, severity), (subtitle, 24.0, colors.muted)] {
        let mut job = egui::text::LayoutJob::simple(
            text,
            egui::FontId::proportional(13.0),
            color,
            (rect.width() - 18.0).max(0.0),
        );
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        painter.galley(
            rect.left_top() + egui::vec2(9.0, offset),
            painter.layout_job(job),
            color,
        );
    }
    response.clicked()
}

fn detail(ui: &mut Ui, event: &Event, tab: &mut DetailTab, height: f32) {
    let colors = theme::colors(ui.ctx());
    ScrollArea::vertical()
        .id_salt(("detail", &event.computer, &event.channel, event.time, event.record))
        .max_height(height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(
                RichText::new(event.kind().label())
                    .color(colors.secondary_text)
                    .strong(),
            );
            ui.heading(format!("Olay {} · {}", event.id, event.level_label()));
            ui.label(&event.provider);
            ui.label(
                RichText::new(format!("{} · {}", timestamp(event), event.computer))
                    .color(colors.muted),
            );
            let record = event
                .record
                .map_or_else(|| "—".into(), |record| record.to_string());
            ui.label(
                RichText::new(format!(
                    "{} · Kayıt {} · {}",
                    event.channel, record, event.source
                ))
                .color(colors.muted),
            );
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(tab, DetailTab::Explanation, "Olay yorumu");
                ui.selectable_value(tab, DetailTab::Message, "Windows mesajı");
                ui.selectable_value(tab, DetailTab::Xml, "Olay XML’i");
            });
            ui.add_space(6.0);
            if event.clipped {
                ui.colored_label(
                    colors.warning,
                    "Uzun Windows mesajı veya XML önizlemede kısaltıldı.",
                );
            }
            match tab {
                DetailTab::Explanation => {
                    let note = explanation::for_event(event);
                    let sections = explanation::sections(event, note.as_ref());
                    if note.is_none() {
                        ui.label("Bu sağlayıcı ve olay kimliği için hazır yorum bulunmuyor.");
                    }
                    if let Some(note) = &note {
                        ui.heading(note.title);
                    }
                    if !sections.is_empty() && ui.button("Yorumu kopyala").clicked() {
                        let mut content = String::new();
                        if let Some(note) = &note {
                            content.push_str(note.title);
                            content.push_str("\n\n");
                        }
                        for (heading, text) in &sections {
                            content.push_str(heading);
                            content.push('\n');
                            content.push_str(text);
                            content.push_str("\n\n");
                        }
                        ui.ctx().copy_text(content.trim_end().to_owned());
                    }
                    for (heading, text) in sections {
                        ui.add_space(8.0);
                        ui.strong(heading);
                        ui.label(text);
                    }
                }
                DetailTab::Message | DetailTab::Xml => {
                    let xml = *tab == DetailTab::Xml;
                    let content = if xml { &event.xml } else { &event.message };
                    if ui.add_enabled(!content.is_empty(), Button::new("Kopyala")).clicked() {
                        ui.ctx().copy_text(content.clone());
                    }
                    if content.is_empty() {
                        ui.label(if xml {
                            "Olay XML’i okunamadı."
                        } else {
                            "Windows bu sağlayıcının açıklamasını çözemedi. Olay verileri için Olay yorumu veya Olay XML’i sekmesine bakabilirsin."
                        });
                    } else if xml {
                        ui.label(RichText::new(content).monospace());
                    } else {
                        ui.label(content);
                    }
                }
            }
        });
}
