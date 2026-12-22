use super::*;
use egui::{Color32 as Color, *};
use std::sync::atomic::Ordering::Relaxed;
use storage::size;

const NAVY: Color = Color::from_rgb(17, 37, 60);
const MINT: Color = Color::from_rgb(72, 223, 192);
const TEAL: Color = Color::from_rgb(0, 116, 111);
const MUTED: Color = Color::from_rgb(89, 109, 133);
const PALE: Color = Color::from_rgb(174, 195, 216);
const LINE: Color = Color::from_rgb(215, 226, 235);
const BG: Color = Color::from_rgb(242, 246, 250);
const RED: Color = Color::from_rgb(184, 52, 66);
const WHITE: Color = Color::WHITE;

pub fn style(ctx: &Context) {
    ctx.set_visuals(Visuals::light());
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(9., 9.);
        s.spacing.button_padding = vec2(12., 7.);
        s.spacing.interact_size.y = 30.;
        s.visuals.override_text_color = Some(NAVY);
        s.visuals.panel_fill = BG;
        s.visuals.window_fill = WHITE;
        s.visuals.extreme_bg_color = WHITE;
        s.visuals.selection.bg_fill = Color::from_rgb(176, 233, 225);
        s.visuals.selection.stroke = Stroke::new(1., TEAL);
        s.visuals.widgets.inactive.weak_bg_fill = WHITE;
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1., LINE);
        s.visuals.widgets.hovered.weak_bg_fill = Color::from_rgb(223, 241, 245);
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1., TEAL);
        s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., LINE);
        for style in [TextStyle::Body, TextStyle::Button] {
            s.text_styles.insert(style, FontId::proportional(15.));
        }
    });
}
fn primary(label: &str) -> Button<'_> {
    Button::new(RichText::new(label).strong().color(WHITE))
        .fill(TEAL)
        .corner_radius(7)
}
fn card() -> Frame {
    Frame::new()
        .fill(WHITE)
        .stroke(Stroke::new(1., LINE))
        .corner_radius(14)
        .inner_margin(24)
}
fn small(text: &str, color: Color) -> RichText {
    RichText::new(text).size(12.).strong().color(color)
}
fn field(ui: &mut Ui, title: &str, text: &mut String, hint: &str, secret: bool) -> Response {
    ui.label(RichText::new(title).size(14.).strong());
    ui.add(
        TextEdit::singleline(text)
            .hint_text(hint)
            .password(secret)
            .margin(Margin::symmetric(10, 9))
            .desired_width(f32::INFINITY),
    )
}
fn logo(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(42., 42.), Sense::hover());
    let p = ui.painter();
    for (y, c) in [(12., Color::from_rgb(86, 135, 235)), (6., TEAL), (0., MINT)] {
        let center = rect.center() + vec2(0., y - 6.);
        p.add(Shape::convex_polygon(
            vec![
                center + vec2(-20., 0.),
                center + vec2(0., -11.),
                center + vec2(20., 0.),
                center + vec2(0., 11.),
            ],
            c,
            Stroke::NONE,
        ));
    }
}
fn nav_button(ui: &mut Ui, name: &str, selected: bool) -> Response {
    let button = Button::new(RichText::new(name).color(if selected { MINT } else { WHITE }))
        .truncate()
        .corner_radius(7)
        .fill(if selected {
            Color::from_rgb(34, 66, 89)
        } else {
            NAVY
        })
        .stroke(Stroke::NONE);
    ui.add_sized([ui.available_width(), 36.], button)
        .on_hover_text(name)
}
fn sidebar_toggle(ui: &mut Ui, collapsed: &mut bool) {
    let (rect, response) = ui.allocate_exact_size(vec2(32., 32.), Sense::click());
    let p = ui.painter();
    let center = rect.center();
    if response.hovered() {
        p.rect_filled(rect, 6, Color::from_rgb(34, 66, 89));
    }
    let stroke = Stroke::new(1.7, if response.hovered() { MINT } else { PALE });
    p.rect_stroke(
        Rect::from_center_size(center, vec2(20., 16.)),
        3,
        stroke,
        StrokeKind::Inside,
    );
    p.line_segment([center + vec2(-3., -7.), center + vec2(-3., 7.)], stroke);
    let direction = if *collapsed { 1. } else { -1. };
    let arrow = center + vec2(3., 0.);
    p.add(Shape::line(
        vec![
            arrow + vec2(-1.6 * direction, -3.),
            arrow + vec2(1.6 * direction, 0.),
            arrow + vec2(-1.6 * direction, 3.),
        ],
        stroke,
    ));
    if response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if *collapsed {
            "Show sidebar"
        } else {
            "Hide sidebar"
        })
        .clicked()
    {
        *collapsed = !*collapsed;
    }
}

fn properties(ui: &mut Ui, fields: &[(String, String)]) {
    for (i, (key, value)) in fields.iter().enumerate() {
        Frame::new()
            .fill(if i % 2 == 0 { BG } else { WHITE })
            .corner_radius(5)
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(117., 18.),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(117.);
                            ui.add(
                                Label::new(RichText::new(key).size(14.).strong().color(MUTED))
                                    .wrap(),
                            );
                        },
                    );
                    ui.add(Label::new(value).wrap().selectable(true));
                });
            });
    }
}
impl App {
    pub fn draw(&mut self, ctx: &Context) {
        let busy = self.job.is_some();
        if self.collapsed {
            SidePanel::left("collapsed")
                .exact_width(52.)
                .resizable(false)
                .frame(Frame::new().fill(NAVY).inner_margin(10))
                .show(ctx, |ui| {
                    ui.add_space(21.);
                    sidebar_toggle(ui, &mut self.collapsed);
                });
        } else {
            SidePanel::left("sidebar")
                .exact_width(232.)
                .resizable(false)
                .frame(Frame::new().fill(NAVY).inner_margin(18))
                .show(ctx, |ui| {
                    ui.add_space(8.);
                    ui.horizontal(|ui| {
                        logo(ui);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.;
                            ui.label(RichText::new("rus3b").size(27.).strong().color(WHITE));
                            ui.label(RichText::new("Rust S3 Browser").size(13.).color(PALE));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            sidebar_toggle(ui, &mut self.collapsed)
                        });
                    });
                    ui.add_space(30.);
                    ui.add_enabled_ui(!busy, |ui| {
                        if let Some(session) = &self.session {
                            ui.label(small("CONNECTED", MINT));
                            ui.add(
                                Label::new(
                                    RichText::new(
                                        if self.form.name.is_empty()
                                            && self.form.endpoint_url.is_empty()
                                        {
                                            "Amazon S3"
                                        } else if self.form.name.is_empty() {
                                            self.form
                                                .endpoint_url
                                                .as_str()
                                                .trim_start_matches("https://")
                                        } else {
                                            &self.form.name
                                        },
                                    )
                                    .color(WHITE),
                                )
                                .truncate(),
                            );
                            ui.label(RichText::new(&self.form.region).color(PALE));
                            ui.add_space(15.);
                            ui.label(small(&format!("BUCKETS   {}", session.buckets.len()), PALE));
                            ui.add(
                                TextEdit::singleline(&mut self.bucket_filter)
                                    .hint_text("Find bucket")
                                    .desired_width(f32::INFINITY)
                                    .margin(7),
                            );
                            let mut choice = None;
                            ScrollArea::vertical()
                                .max_height((ui.available_height() - 56.).max(60.))
                                .show(ui, |ui| {
                                    for bucket in &session.buckets {
                                        if !bucket
                                            .to_lowercase()
                                            .contains(&self.bucket_filter.to_lowercase())
                                        {
                                            continue;
                                        }
                                        let active = session
                                            .page
                                            .as_ref()
                                            .is_some_and(|p| p.location.bucket == *bucket);
                                        if nav_button(ui, bucket, active).clicked() {
                                            choice = Some(bucket.clone())
                                        }
                                    }
                                });
                            if let Some(bucket) = choice {
                                self.navigate(
                                    ctx,
                                    Location {
                                        bucket,
                                        ..Default::default()
                                    },
                                )
                            }
                            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                                if nav_button(ui, "Disconnect", true).clicked() {
                                    self.session = None;
                                    self.clear_form();
                                }
                            });
                        } else {
                            if nav_button(ui, "+   New connection", !self.unlocked).clicked() {
                                self.clear_form();
                            }
                            ui.add_space(18.);
                            ui.label(small("SAVED PROFILES", PALE));
                            if self.profiles.is_empty() {
                                ui.label(
                                    RichText::new("Save a connection to find it here next time.")
                                        .size(14.)
                                        .color(PALE),
                                );
                            }
                            let mut choice = None;
                            ScrollArea::vertical()
                                .max_height((ui.available_height() - 65.).max(60.))
                                .show(ui, |ui| {
                                    for p in &self.profiles {
                                        if nav_button(
                                            ui,
                                            &p.name,
                                            self.unlocked && p.name == self.form.name,
                                        )
                                        .clicked()
                                        {
                                            choice = Some(p.clone())
                                        }
                                    }
                                });
                            if let Some(mut p) = choice {
                                self.form = p.clone();
                                self.unlocked = true;
                                self.save = false;
                                self.start(ctx, "Unlocking profile…", async move {
                                    p.unlock()?;
                                    Ok(Reply::Unlocked(p))
                                });
                            }
                            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                                ui.label(RichText::new("Pronounced “Ruseb”").size(13.).color(PALE));
                            });
                        }
                    });
                });
        }
        if self.job.is_some() || !self.status.is_empty() {
            TopBottomPanel::bottom("status")
                .frame(Frame::new().fill(WHITE).inner_margin(12))
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(job) = &self.job {
                            ui.spinner();
                            ui.label(&job.label);
                            if let Some(p) = &job.progress {
                                ui.label(format!(
                                    "{} complete  ·  {}",
                                    p.completed.load(Relaxed),
                                    size(p.bytes.load(Relaxed))
                                ));
                                if ui.button("Cancel").clicked() {
                                    p.cancel.store(true, Relaxed);
                                }
                            }
                        } else {
                            if ui.button("Dismiss").clicked() {
                                self.status.clear()
                            }
                            ui.label(&self.status);
                        }
                    });
                });
        }
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(24))
            .show(ctx, |ui| {
                if busy {
                    ui.disable();
                }
                if let Some(session) = &self.session {
                    if session.page.is_none() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(150.);
                            logo(ui);
                            ui.heading(if session.buckets.is_empty() {
                                "No buckets found"
                            } else {
                                "Choose a bucket"
                            });
                            ui.label("Use the sidebar to browse your storage.");
                        });
                    } else {
                        self.browser(ctx, ui);
                    }
                } else {
                    self.connection(ctx, ui);
                }
            });
        self.modal(ctx);
    }

    fn connection(&mut self, ctx: &Context, ui: &mut Ui) {
        let width = ui.available_width().min(548.);
        ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(((ui.available_height() - 565.) * 0.4).max(0.));
            ui.vertical_centered(|ui| {
                ui.allocate_ui_with_layout(vec2(width, 0.), Layout::top_down(Align::Min), |ui| {
                    ui.label(small("CONNECTION", TEAL));
                    ui.label(
                        RichText::new(if self.unlocked {
                            &self.form.name
                        } else {
                            "Connect to storage"
                        })
                        .size(30.)
                        .strong(),
                    );
                    ui.label(
                        RichText::new("Browse Amazon S3 or an S3-compatible service.").color(MUTED),
                    );
                    ui.add_space(10.);
                    card().show(ui, |ui| {
                        ui.set_width(width - 50.);
                        ui.add_enabled_ui(!self.unlocked, |ui| {
                            field(
                                ui,
                                "Endpoint URL",
                                &mut self.form.endpoint_url,
                                "Amazon S3  ·  leave blank for AWS",
                                false,
                            );
                            ui.columns(2, |cols| {
                                field(
                                    &mut cols[0],
                                    "Region",
                                    &mut self.form.region,
                                    "us-east-1",
                                    false,
                                );
                                field(
                                    &mut cols[1],
                                    "Bucket  ·  optional",
                                    &mut self.form.bucket,
                                    "List all buckets",
                                    false,
                                );
                            });
                            field(
                                ui,
                                "Access key ID",
                                &mut self.form.access_key,
                                "Access key",
                                false,
                            );
                            field(
                                ui,
                                "Secret access key",
                                &mut self.form.secret,
                                "Secret key",
                                true,
                            );
                        });
                        if !self.unlocked {
                            ui.checkbox(
                                &mut self.save,
                                "Save profile and keep the secret in my desktop keyring",
                            );
                            if self.save {
                                field(
                                    ui,
                                    "Profile name",
                                    &mut self.form.name,
                                    "Name this connection",
                                    false,
                                );
                            }
                        } else if ui.button("Remove saved profile").clicked() {
                            self.dialog = Some(Dialog::Remove(self.form.clone()))
                        }
                        ui.add_space(4.);
                        if ui
                            .add_sized([ui.available_width(), 42.], primary("Connect"))
                            .clicked()
                        {
                            self.connect(ctx)
                        }
                    });
                });
            });
        });
    }
}
impl App {
    fn browser(&mut self, ctx: &Context, ui: &mut Ui) {
        let location = self.page().location.clone();
        let mut destination = None;
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                vec2((ui.available_width() - 350.).max(125.), 32.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.add(
                        Label::new(RichText::new(&location.bucket).size(24.).strong()).truncate(),
                    )
                    .on_hover_text(&location.bucket);
                },
            );
            if ui.button("Bucket info").clicked() {
                self.info(ctx, None)
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(primary("Upload files")).clicked() {
                    if let Some(paths) = rfd::FileDialog::new().pick_files() {
                        self.dialog = Some(Dialog::Upload(paths, location.prefix.clone()));
                    }
                }
                if ui.button("Refresh").clicked() {
                    self.refresh(ctx)
                }
            });
        });
        if self.job.is_none() && self.dialog.is_none() {
            let paths: Vec<_> = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .collect()
            });
            if !paths.is_empty() {
                self.dialog = Some(Dialog::Upload(paths, location.prefix.clone()))
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.link("Root").clicked() {
                destination = Some(String::new())
            }
            let mut path = String::new();
            for part in location.prefix.split_terminator('/') {
                path.push_str(part);
                path.push('/');
                ui.label("/");
                if ui
                    .link(if part.is_empty() { "(empty)" } else { part })
                    .clicked()
                {
                    destination = Some(path.clone())
                }
            }
        });
        ui.add_space(3.);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(
                    TextEdit::singleline(&mut self.filter)
                        .hint_text("Filter loaded objects")
                        .desired_width(200.)
                        .margin(7),
                )
                .changed()
            {
                self.selected.clear();
            }
            let mut versions = location.versions;
            if ui.checkbox(&mut versions, "Show versions").changed() {
                self.navigate(
                    ctx,
                    Location {
                        versions,
                        ..location.clone()
                    },
                );
            }
            ui.label("Page size");
            if ui
                .add(DragValue::new(&mut self.limit).range(1..=1000))
                .changed()
            {
                self.limit = self.limit.clamp(1, 1000)
            }
        });
        let items: Vec<_> = self
            .selected
            .iter()
            .map(|&i| self.page().rows[i].clone())
            .collect();
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Sign URL")
                .on_hover_text("Create a download link, upload link or form")
                .clicked()
            {
                let source = match items.as_slice() {
                    [item] if !item.deleted => item.clone(),
                    _ => Item {
                        key: location.prefix.clone(),
                        folder: true,
                        ..Default::default()
                    },
                };
                self.dialog = Some(Dialog::Share(Draft::new(source, self.default_expiry)));
            }
            if items.is_empty() {
                ui.label(
                    RichText::new("Select a file for actions or drop files here to upload.")
                        .color(MUTED),
                );
            } else {
                if ui.button(format!("Clear ({})", items.len())).clicked() {
                    self.selected.clear();
                }
                let readable = items.iter().all(|i| !i.deleted);
                if ui.add_enabled(readable, Button::new("Download")).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                        self.transfer(ctx, Action::Download(items.clone(), dir))
                    }
                }
                if items.len() == 1 && readable {
                    if ui.button("Details").clicked() {
                        self.info(ctx, Some(items[0].clone()))
                    }
                }
                if ui.button(RichText::new("Delete").color(RED)).clicked() {
                    self.dialog = Some(Dialog::Delete(items))
                }
            }
        });
        let query = self.filter.to_lowercase();
        let page = self.session.as_ref().unwrap().page.as_ref().unwrap();
        let visible: Vec<_> = page
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| query.is_empty() || r.key.to_lowercase().contains(&query))
            .collect();
        let mut more = false;
        let mut sign = None;
        Frame::new()
            .fill(WHITE)
            .stroke(Stroke::new(1., LINE))
            .corner_radius(10)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let mut all = visible.iter().any(|(_, r)| !r.folder)
                        && visible
                            .iter()
                            .filter(|(_, r)| !r.folder)
                            .all(|(i, _)| self.selected.contains(i));
                    if ui.checkbox(&mut all, "").changed() {
                        self.selected.clear();
                        if all {
                            self.selected
                                .extend(visible.iter().filter(|(_, r)| !r.folder).map(|(i, _)| *i))
                        }
                    }
                    ui.label(small("NAME", MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_sized([144., 22.], Label::new(small("MODIFIED  ·  UTC", MUTED)));
                        ui.add_sized([85., 22.], Label::new(small("SIZE", MUTED)));
                    });
                });
                ui.separator();
                if visible.is_empty() {
                    ui.label(if page.rows.is_empty() {
                        "This folder is empty."
                    } else {
                        "No matches on loaded pages."
                    });
                }
                ScrollArea::vertical()
                    .id_salt((&location.bucket, &location.prefix, location.versions))
                    .max_height((ui.available_height() - 64.).max(60.))
                    .auto_shrink([false, false])
                    .show_rows(ui, 34., visible.len(), |ui, range| {
                        for idx in range {
                            let (i, row) = visible[idx];
                            ui.push_id(i, |ui| {
                                ui.horizontal(|ui| {
                                    ui.set_min_height(34.);
                                    let mut checked = self.selected.contains(&i);
                                    if row.folder {
                                        ui.add_space(20.);
                                    } else {
                                        ui.checkbox(&mut checked, "");
                                    }
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if !row.folder {
                                            let date = row
                                                .modified
                                                .get(..16)
                                                .unwrap_or(&row.modified)
                                                .replace('T', " ");
                                            ui.add_sized(
                                                [144., 24.],
                                                Label::new(
                                                    RichText::new(date).size(13.).color(MUTED),
                                                ),
                                            );
                                            ui.add_sized(
                                                [85., 24.],
                                                Label::new(
                                                    RichText::new(if row.deleted {
                                                        "—".into()
                                                    } else {
                                                        size(row.size as u64)
                                                    })
                                                    .size(13.),
                                                ),
                                            );
                                        }
                                        let mut name = row
                                            .key
                                            .strip_prefix(&location.prefix)
                                            .unwrap_or(&row.key)
                                            .to_owned();
                                        if name.is_empty() {
                                            name = "(folder marker)".into()
                                        }
                                        if let Some(version) = &row.version {
                                            name = format!(
                                                "{}{}{}  ·  {}",
                                                if row.deleted { "Deleted   " } else { "" },
                                                if row.latest { "Latest   " } else { "" },
                                                name,
                                                version
                                            );
                                        }
                                        let color = if row.deleted {
                                            RED
                                        } else if row.folder {
                                            TEAL
                                        } else {
                                            NAVY
                                        };
                                        let label =
                                            Label::new(RichText::new(name).color(color).strong())
                                                .truncate()
                                                .sense(Sense::click());
                                        let response = ui
                                            .allocate_ui_with_layout(
                                                vec2(ui.available_width(), 30.),
                                                Layout::left_to_right(Align::Center),
                                                |ui| {
                                                    if row.folder {
                                                        let (rect, _) = ui.allocate_exact_size(
                                                            vec2(19., 15.),
                                                            Sense::hover(),
                                                        );
                                                        ui.painter().rect_filled(
                                                            rect,
                                                            3,
                                                            Color::from_rgb(240, 175, 59),
                                                        );
                                                        ui.painter().rect_filled(
                                                            Rect::from_min_size(
                                                                rect.min - vec2(0., 2.),
                                                                vec2(9., 6.),
                                                            ),
                                                            2,
                                                            Color::from_rgb(240, 175, 59),
                                                        );
                                                    }
                                                    ui.add(label)
                                                        .on_hover_cursor(CursorIcon::PointingHand)
                                                },
                                            )
                                            .inner;
                                        if !row.deleted {
                                            response.context_menu(|ui| {
                                                if ui.button("Sign URL").clicked() {
                                                    sign = Some(row.clone());
                                                    ui.close();
                                                }
                                            });
                                        }
                                        if response.clicked() {
                                            if row.folder {
                                                destination = Some(row.key.clone())
                                            } else {
                                                checked = !checked
                                            }
                                        }
                                    });
                                    if checked {
                                        self.selected.insert(i);
                                    } else {
                                        self.selected.remove(&i);
                                    }
                                });
                            });
                        }
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} shown   ·   {} loaded",
                            visible.len(),
                            page.rows.len()
                        ))
                        .color(MUTED),
                    );
                    if page.more.is_some() && ui.button("Load more").clicked() {
                        more = true
                    }
                });
            });
        if let Some(row) = sign {
            self.dialog = Some(Dialog::Share(Draft::new(row, self.default_expiry)));
        }
        if more {
            self.navigate(
                ctx,
                Location {
                    cursor: page.more.clone(),
                    ..location
                },
            )
        } else if let Some(prefix) = destination {
            self.navigate(ctx, Location { prefix, ..location })
        }
    }

    fn modal(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let response = Modal::new(Id::new("dialog"))
            .frame(card())
            .show(ctx, |ui| self.dialog_content(ctx, ui, &mut dialog));
        if !response.inner && !response.should_close() {
            self.dialog = Some(dialog)
        }
    }

    fn dialog_content(&mut self, ctx: &Context, ui: &mut Ui, dialog: &mut Dialog) -> bool {
        let mut close = false;
        ui.set_width(460.);
        match dialog {
            Dialog::Text(title, text) => {
                ui.heading(*title);
                ScrollArea::vertical().max_height(310.).show(ui, |ui| {
                    ui.add(Label::new(text.as_str()).wrap().selectable(true));
                });
                if ui.button("Copy to clipboard").clicked() {
                    ctx.copy_text(text.clone());
                    close = true;
                }
            }
            Dialog::Remove(p) => {
                ui.heading("Remove saved profile?");
                ui.label(format!(
                    "Remove {} and its secret from this computer?",
                    p.name
                ));
                if ui.button(RichText::new("Remove").color(RED)).clicked() {
                    let profile = p.clone();
                    self.start(ctx, "Removing profile…", async move {
                        Ok(Reply::Profiles(profile.remove()?))
                    });
                    close = true;
                }
            }
            Dialog::Upload(paths, prefix) => {
                ui.heading(format!("Upload to {}", self.page().location.bucket));
                field(ui, "Destination folder", prefix, "Bucket root", false);
                ScrollArea::vertical().max_height(170.).show(ui, |ui| {
                    for p in paths.iter() {
                        ui.label(p.display().to_string());
                    }
                });
                ui.colored_label(RED, "Files with matching keys may be overwritten.");
                if ui
                    .add(primary(&format!("Upload {} files", paths.len())))
                    .clicked()
                {
                    if !prefix.is_empty() && !prefix.ends_with('/') {
                        prefix.push('/')
                    }
                    self.transfer(ctx, Action::Upload(paths.clone(), prefix.clone()));
                    close = true;
                }
            }
            Dialog::Delete(items) => {
                ui.heading(format!("Delete from {}?", self.page().location.bucket));
                ui.colored_label(RED,"This can permanently delete objects and versions. Removing a delete marker can restore an older version.");
                ScrollArea::vertical().max_height(230.).show(ui, |ui| {
                    for item in items.iter() {
                        ui.label(format!(
                            "{}  {}",
                            item.key,
                            item.version.as_deref().unwrap_or("")
                        ));
                    }
                });
                if ui
                    .add(
                        Button::new(
                            RichText::new(format!("Delete {} selected", items.len())).color(WHITE),
                        )
                        .fill(RED),
                    )
                    .clicked()
                {
                    self.transfer(ctx, Action::Delete(items.clone()));
                    close = true;
                }
            }
            Dialog::Details(details) => {
                ui.set_width(540.);
                ui.label(RichText::new(details.title).size(23.).strong());
                ScrollArea::vertical()
                    .max_height(ui.ctx().screen_rect().height() * 0.58)
                    .show(ui, |ui| {
                        ui.add(
                            Label::new(RichText::new(&details.name).strong().color(TEAL))
                                .wrap()
                                .selectable(true),
                        );
                        ui.add_space(5.);
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.y = 1.;
                            properties(ui, &details.fields);
                            if !details.metadata.is_empty() {
                                ui.add_space(12.);
                                ui.label(small("CUSTOM METADATA", TEAL));
                                ui.add_space(6.);
                                properties(ui, &details.metadata);
                            }
                        });
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add(primary("Copy details")).clicked() {
                        ctx.copy_text(details.copy_text());
                    }
                    close = ui.button("Close").clicked();
                });
                return close;
            }
            Dialog::Share(draft) => {
                ui.set_width(510.);
                ui.label(RichText::new("Create signed access").size(23.).strong());
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut draft.method, Method::Get, "GET · download");
                    ui.selectable_value(&mut draft.method, Method::Put, "PUT · upload");
                    ui.selectable_value(&mut draft.method, Method::Post, "POST · form");
                });
                let bucket = self.page().location.bucket.clone();
                field(
                    ui,
                    &format!("Object path in {bucket}"),
                    &mut draft.path,
                    "/folder/file.txt",
                    false,
                );
                let target = draft.target();
                match &target {
                    Err(e) => {
                        ui.colored_label(MUTED, e.to_string());
                    }
                    Ok(item) if item.version.is_some() => {
                        ui.add(
                            Label::new(format!("Version   {}", item.version.as_deref().unwrap()))
                                .truncate(),
                        );
                    }
                    Ok(_) => {
                        ui.colored_label(MUTED, "The object can be created after you sign.");
                    }
                }
                ui.separator();
                let expiry = &mut draft.expiry;
                ui.horizontal(|ui| {
                    ui.label("Expires in");
                    ui.add(DragValue::new(&mut expiry.count).range(1..=expiry.unit.max_count()));
                    for unit in [Unit::Minutes, Unit::Hours, Unit::Days] {
                        ui.selectable_value(&mut expiry.unit, unit, format!("{unit:?}"));
                    }
                    expiry.count = expiry.count.clamp(1, expiry.unit.max_count());
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Maximum 7 days").size(13.).color(MUTED));
                    if *expiry == self.default_expiry {
                        ui.colored_label(TEAL, "Current default");
                    } else if ui.button("Save as default").clicked() {
                        match expiry.save() {
                            Ok(()) => {
                                self.default_expiry = *expiry;
                                draft.error.clear();
                            }
                            Err(e) => draft.error = format!("Could not save default. {e}"),
                        }
                    }
                });
                if !draft.error.is_empty() {
                    ui.colored_label(RED, &draft.error);
                }
                if draft.method == Method::Post {
                    ui.horizontal(|ui| {
                        ui.label("Maximum size");
                        ui.add(
                            DragValue::new(&mut draft.max_mb)
                                .range(1..=5120)
                                .suffix(" MiB"),
                        );
                    });
                }
                if draft.method != Method::Get {
                    ui.colored_label(
                        RED,
                        "Anyone with this signature can create or replace this object.",
                    );
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            target.is_ok(),
                            primary(if draft.method == Method::Post {
                                "Generate form"
                            } else {
                                "Generate URL"
                            }),
                        )
                        .clicked()
                    {
                        let item = target.unwrap();
                        let client = self.session.as_ref().unwrap().client.clone();
                        let (p, method, secs, max) = (
                            self.form.clone(),
                            draft.method,
                            expiry.seconds(),
                            draft.max_mb,
                        );
                        self.start(ctx, "Signing…", async move {
                            Ok(Reply::Text(
                                if method == Method::Post {
                                    "Signed form"
                                } else {
                                    "Signed URL"
                                },
                                storage::share(client, p, bucket, item, method, secs, max).await?,
                            ))
                        });
                        close = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
                return close;
            }
        }
        if ui.button("Close").clicked() {
            close = true;
        }
        close
    }
}
