#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod profile;
mod signing;
mod storage;
use signing::{Draft, Expiry, Unit};
#[cfg(test)]
mod tests;
mod transfer;
mod view;
use anyhow::Result;
use aws_sdk_s3::Client;
use eframe::egui::{self, Context};
use profile::Profile;
use std::{collections::BTreeSet, path::PathBuf, sync::mpsc, time::Duration};
use storage::{Item, Location, Method, Page};
use transfer::{Action, Progress};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080., 720.])
            .with_min_inner_size([860., 590.])
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../packaging/rus3b.png"))
                    .unwrap(),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "rus3b  ·  Rust S3 Browser",
        options,
        Box::new(|cc| {
            view::style(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
    )
}

struct Session {
    client: Client,
    buckets: Vec<String>,
    page: Option<Page>,
}
enum Reply {
    Connected(Session, Option<Vec<Profile>>),
    Profiles(Vec<Profile>),
    Unlocked(Profile),
    Listed(Page),
    Details(storage::Details),
    Text(&'static str, String),
    Finished(String, bool),
}
enum Dialog {
    Upload(Vec<PathBuf>, String),
    Delete(Vec<Item>),
    Share(Draft),
    Details(storage::Details),
    Text(&'static str, String),
    Remove(Profile),
}

struct Job {
    label: String,
    receiver: mpsc::Receiver<Result<Reply>>,
    progress: Option<Progress>,
}
struct App {
    runtime: tokio::runtime::Runtime,
    profiles: Vec<Profile>,
    form: Profile,
    save: bool,
    unlocked: bool,
    session: Option<Session>,
    job: Option<Job>,
    dialog: Option<Dialog>,
    status: String,
    selected: BTreeSet<usize>,
    filter: String,
    bucket_filter: String,
    default_expiry: Expiry,
    collapsed: bool,
    limit: i32,
}
impl App {
    fn new() -> Self {
        let mut app = Self {
            runtime: tokio::runtime::Runtime::new().unwrap(),
            profiles: vec![],
            form: Profile::default(),
            save: false,
            unlocked: false,
            session: None,
            job: None,
            dialog: None,
            status: String::new(),
            selected: BTreeSet::new(),
            filter: String::new(),
            bucket_filter: String::new(),
            default_expiry: Expiry::default(),
            collapsed: false,
            limit: 100,
        };
        match Expiry::load() {
            Ok(expiry) => app.default_expiry = expiry,
            Err(e) => app.dialog = Some(Dialog::Text("Cannot read default expiry", e.to_string())),
        }
        match profile::load() {
            Ok(p) => app.profiles = p,
            Err(e) => app.dialog = Some(Dialog::Text("Cannot read profiles", e.to_string())),
        }
        app
    }
    fn start(
        &mut self,
        ctx: &Context,
        label: impl Into<String>,
        future: impl Future<Output = Result<Reply>> + Send + 'static,
    ) {
        if self.job.is_some() {
            return;
        }
        let (tx, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        self.runtime.spawn(async move {
            let _ = tx.send(future.await);
            ctx.request_repaint();
        });
        self.job = Some(Job {
            label: label.into(),
            receiver,
            progress: None,
        });
        self.status.clear();
    }

    fn connect(&mut self, ctx: &Context) {
        let profile = self.form.clone();
        let save = self.save;
        let limit = self.limit;
        self.start(ctx, "Connecting…", async move {
            let client = profile.client()?;
            let buckets = storage::buckets(&client, &profile).await?;
            let page = if buckets.len() == 1 {
                let location = Location {
                    bucket: buckets[0].clone(),
                    ..Default::default()
                };
                Some(storage::list(&client, location, limit).await?)
            } else {
                None
            };
            let profiles = if save { Some(profile.save()?) } else { None };
            Ok(Reply::Connected(
                Session {
                    client,
                    buckets,
                    page,
                },
                profiles,
            ))
        });
    }
    fn navigate(&mut self, ctx: &Context, location: Location) {
        let client = self.session.as_ref().unwrap().client.clone();
        let limit = self.limit;
        self.start(
            ctx,
            format!("Loading  {}/{}", location.bucket, location.prefix),
            async move {
                Ok(Reply::Listed(
                    storage::list(&client, location, limit).await?,
                ))
            },
        )
    }
    fn refresh(&mut self, ctx: &Context) {
        let mut location = self.page().location.clone();
        location.cursor = None;
        self.navigate(ctx, location)
    }
    fn page(&self) -> &Page {
        self.session.as_ref().unwrap().page.as_ref().unwrap()
    }
    fn info(&mut self, ctx: &Context, item: Option<Item>) {
        let client = self.session.as_ref().unwrap().client.clone();
        let bucket = self.page().location.bucket.clone();
        self.start(ctx, "Reading details…", async move {
            Ok(Reply::Details(
                storage::details(client, bucket, item).await?,
            ))
        })
    }
    fn transfer(&mut self, ctx: &Context, action: Action) {
        let client = self.session.as_ref().unwrap().client.clone();
        let bucket = self.page().location.bucket.clone();
        let progress = Progress::default();
        let worker = progress.clone();
        let refresh = !matches!(action, Action::Download(..));
        let label = match &action {
            Action::Upload(files, _) => format!("Uploading {} files", files.len()),
            Action::Download(items, _) => format!("Downloading {} files", items.len()),
            Action::Delete(items) => format!("Deleting {} objects", items.len()),
        };
        let cancel = !matches!(action, Action::Delete(_));
        self.start(ctx, label, async move {
            let result = transfer::run(client, bucket, action, worker.clone()).await;
            let count = worker.completed.load(std::sync::atomic::Ordering::Relaxed);
            Ok(Reply::Finished(
                match result {
                    Ok(s) => s,
                    Err(e) => format!("{count} completed. {e:#}"),
                },
                refresh,
            ))
        });
        if cancel {
            self.job.as_mut().unwrap().progress = Some(progress);
        }
    }

    fn poll(&mut self, ctx: &Context) {
        let Some(job) = &self.job else { return };
        ctx.request_repaint_after(Duration::from_millis(100));
        let result = match job.receiver.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => Err(anyhow::anyhow!("The background task stopped unexpectedly.")),
        };
        self.job = None;
        match result {
            Err(e) => self.dialog = Some(Dialog::Text("Request failed", format!("{e:#}"))),
            Ok(Reply::Profiles(p)) => {
                self.profiles = p;
                self.clear_form();
            }
            Ok(Reply::Unlocked(p)) => {
                self.form = p;
                self.save = false;
                self.unlocked = true;
            }
            Ok(Reply::Connected(session, profiles)) => {
                if let Some(p) = profiles {
                    self.profiles = p;
                }
                self.session = Some(session);
            }
            Ok(Reply::Listed(page)) => {
                if page.location.cursor.is_some() {
                    let current = self.session.as_mut().unwrap().page.as_mut().unwrap();
                    current.rows.extend(page.rows);
                    current.more = page.more;
                } else {
                    self.selected.clear();
                    self.filter.clear();
                    self.session.as_mut().unwrap().page = Some(page);
                }
            }
            Ok(Reply::Details(d)) => self.dialog = Some(Dialog::Details(d)),
            Ok(Reply::Text(title, s)) => self.dialog = Some(Dialog::Text(title, s)),
            Ok(Reply::Finished(s, refresh)) => {
                if refresh {
                    self.refresh(ctx)
                }
                self.status = s;
            }
        }
    }
    fn clear_form(&mut self) {
        self.form = Profile::default();
        self.unlocked = false;
        self.save = false;
        self.status.clear();
        self.bucket_filter.clear();
        self.selected.clear();
        self.filter.clear();
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        self.draw(ctx);
    }
}
