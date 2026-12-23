use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui::{self, RichText};
use bga_clutterly::bloat::{self, BloatPackage};
use bga_clutterly::categories;
use bga_clutterly::cleaner::{clean, CleanOptions, CleanReport};
use bga_clutterly::config::{AppConfig, ScheduleKind};
use bga_clutterly::elevate;
use bga_clutterly::format::format_bytes;
use bga_clutterly::history::{HistoryLog, HistoryStore};
use bga_clutterly::paths::{self, ScanEnv};
use bga_clutterly::scanner::{scan, ScanOptions, ScanReport};
use bga_clutterly::scheduler;
use bga_clutterly::startup::{self, StartupItem};
use bga_clutterly::system::{HealthMonitor, SystemHealth};
use bga_clutterly::{APP_NAME, APP_SUBTITLE};

use super::theme::{self, AQUA, CYAN, GOLD, MUTED, OK, SAPPHIRE, TEXT};
use super::tray::{TrayCommand, TrayHandle};
use super::widgets::{
    admin_badge, full_card, metric_card, nav_button, optional_badge, page_header, safe_badge,
    status_banner, usage_color,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Dashboard,
    Cleaner,
    Startup,
    Bloat,
    KeepClean,
    History,
}

enum WorkerMsg {
    ScanDone(Result<ScanReport, String>),
    CleanDone {
        scan: ScanReport,
        clean: CleanReport,
        trigger: String,
    },
    AutoCheck {
        due: bool,
        temp_bytes: u64,
    },
    TaskStatus {
        installed: bool,
        message: Option<String>,
        error: Option<String>,
    },
    StartupLoaded(Vec<StartupItem>),
    BloatLoaded(Result<Vec<BloatPackage>, String>),
    BloatRemoved {
        name: String,
        result: Result<Vec<BloatPackage>, String>,
    },
    Failed(String),
}

pub struct OptimizerApp {
    env: ScanEnv,
    config: AppConfig,
    history: HistoryLog,
    history_store: HistoryStore,
    health_monitor: HealthMonitor,
    health: SystemHealth,
    last_health: Instant,
    tab: Tab,
    scan: Option<ScanReport>,
    last_clean: Option<CleanReport>,
    startup_items: Vec<StartupItem>,
    bloat_packages: Vec<BloatPackage>,
    status: String,
    status_error: bool,
    busy: bool,
    task_busy: bool,
    auto_check_inflight: bool,
    confirm_clean: bool,
    confirm_bloat: Option<BloatPackage>,
    worker_tx: Sender<WorkerMsg>,
    worker_rx: Receiver<WorkerMsg>,
    tray: TrayHandle,
    tray_retry_done: bool,
    last_auto_check: Instant,
    pending_auto_clean: bool,
    allow_exit: bool,
    logo: egui::TextureHandle,
    task_installed: Option<bool>,
}

impl OptimizerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let logo = load_logo_texture(&cc.egui_ctx);
        let env = ScanEnv::detect();
        let config = AppConfig::load();
        let history_store = HistoryStore::new();
        let history = history_store.load();
        let mut health_monitor = HealthMonitor::new();
        let health = health_monitor.refresh();
        let (worker_tx, worker_rx) = mpsc::channel();
        let mut app = Self {
            env,
            config,
            history,
            history_store,
            health_monitor,
            health,
            last_health: Instant::now(),
            tab: Tab::Dashboard,
            scan: None,
            last_clean: None,
            startup_items: Vec::new(),
            bloat_packages: Vec::new(),
            status: "Ready. Scan first to see reclaimable space.".into(),
            status_error: false,
            busy: false,
            task_busy: false,
            auto_check_inflight: false,
            confirm_clean: false,
            confirm_bloat: None,
            worker_tx,
            worker_rx,
            tray: TrayHandle::new(),
            tray_retry_done: false,
            last_auto_check: Instant::now(),
            pending_auto_clean: false,
            allow_exit: false,
            logo,
            task_installed: None,
        };
        if let Some(err) = app.tray.error() {
            app.set_error(format!(
                "System tray is unavailable ({err}). Closing the window will quit the app."
            ));
        }
        app.refresh_startup_async();
        app.refresh_bloat_async();
        app
    }

    fn set_status(&mut self, status: impl Into<String>) {
        self.status = status.into();
        self.status_error = false;
    }

    fn set_error(&mut self, status: impl Into<String>) {
        let status = status.into();
        bga_clutterly::diagnostics::log_error(&status);
        self.status = status;
        self.status_error = true;
    }

    fn persist_config(&mut self) {
        self.config.sanitize();
        if let Err(err) = self.config.save() {
            self.set_error(format!("Could not save settings: {err}"));
        }
    }

    fn spawn_job<F>(&self, job: F)
    where
        F: FnOnce() -> WorkerMsg + Send + 'static,
    {
        let tx = self.worker_tx.clone();
        thread::spawn(move || {
            let msg = match catch_unwind(AssertUnwindSafe(job)) {
                Ok(msg) => msg,
                Err(_) => {
                    bga_clutterly::diagnostics::log_error("background worker panicked");
                    WorkerMsg::Failed(
                        "A background task crashed. Details were written to error.log.".into(),
                    )
                }
            };
            let _ = tx.send(msg);
        });
    }

    fn start_scan(&mut self) -> bool {
        if self.busy {
            return false;
        }
        let env = self.env.clone();
        let options = ScanOptions {
            categories: self.config.enabled_categories.clone(),
            log_max_age_days: self.config.log_max_age_days,
        };
        self.busy = true;
        self.set_status("Scanning junk and cache locations…");
        self.spawn_job(move || match catch_unwind(AssertUnwindSafe(|| scan(&env, &options))) {
            Ok(report) => WorkerMsg::ScanDone(Ok(report)),
            Err(_) => WorkerMsg::ScanDone(Err("Scan failed unexpectedly.".into())),
        });
        true
    }

    fn start_clean(&mut self, trigger: &'static str) {
        let Some(scan_report) = self.scan.clone() else {
            self.set_status("Scan first so you can review reclaimable files.");
            return;
        };
        if self.busy {
            return;
        }
        let env = self.env.clone();
        let categories = self.config.enabled_categories.clone();
        let log_max_age_days = self.config.log_max_age_days;
        self.busy = true;
        self.set_status("Cleaning selected categories…");
        self.spawn_job(move || {
            let clean_report = clean(
                &env,
                &scan_report,
                &CleanOptions {
                    dry_run: false,
                    categories: categories.clone(),
                },
            );
            if let Err(err) = HistoryStore::new().record(&clean_report, trigger) {
                bga_clutterly::diagnostics::log_error(&format!("history save failed: {err}"));
            }
            let refreshed = scan(
                &env,
                &ScanOptions {
                    categories,
                    log_max_age_days,
                },
            );
            WorkerMsg::CleanDone {
                scan: refreshed,
                clean: clean_report,
                trigger: trigger.to_string(),
            }
        });
    }

    fn refresh_startup_async(&mut self) {
        let env = self.env.clone();
        self.spawn_job(move || WorkerMsg::StartupLoaded(startup::list_startup_items(&env)));
    }

    fn refresh_bloat_async(&mut self) {
        self.spawn_job(|| WorkerMsg::BloatLoaded(bloat::list_bloat_packages()));
    }

    fn refresh_task_status(&mut self) {
        if self.task_busy {
            return;
        }
        self.task_busy = true;
        self.spawn_job(|| match scheduler::scheduled_task_installed() {
            Ok(installed) => WorkerMsg::TaskStatus {
                installed,
                message: None,
                error: None,
            },
            Err(err) => WorkerMsg::TaskStatus {
                installed: false,
                message: None,
                error: Some(err),
            },
        });
    }

    fn install_task_async(&mut self) {
        if self.task_busy {
            return;
        }
        self.task_busy = true;
        self.set_status("Installing the Windows scheduled task…");
        let config = self.config.clone();
        self.spawn_job(move || {
            let result = std::env::current_exe()
                .map_err(|e| e.to_string())
                .and_then(|exe| scheduler::install_scheduled_task(&exe, &config));
            match result {
                Ok(message) => WorkerMsg::TaskStatus {
                    installed: scheduler::scheduled_task_installed().unwrap_or(true),
                    message: Some(message),
                    error: None,
                },
                Err(err) => WorkerMsg::TaskStatus {
                    installed: scheduler::scheduled_task_installed().unwrap_or(false),
                    message: None,
                    error: Some(err),
                },
            }
        });
    }

    fn remove_task_async(&mut self) {
        if self.task_busy {
            return;
        }
        self.task_busy = true;
        self.set_status("Removing BGA-Clutterly scheduled tasks…");
        self.spawn_job(|| match scheduler::remove_scheduled_task() {
            Ok(message) => WorkerMsg::TaskStatus {
                installed: scheduler::scheduled_task_installed().unwrap_or(false),
                message: Some(message),
                error: None,
            },
            Err(err) => WorkerMsg::TaskStatus {
                installed: scheduler::scheduled_task_installed().unwrap_or(true),
                message: None,
                error: Some(err),
            },
        });
    }

    fn poll_worker(&mut self) {
        loop {
            match self.worker_rx.try_recv() {
                Ok(msg) => self.handle_worker_msg(msg),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.busy = false;
                    self.task_busy = false;
                    self.auto_check_inflight = false;
                    self.set_error("Background task channel closed unexpectedly.");
                    break;
                }
            }
        }
    }

    fn handle_worker_msg(&mut self, msg: WorkerMsg) {
        match msg {
            WorkerMsg::ScanDone(Ok(report)) => {
                self.busy = false;
                self.set_status(format!(
                    "Scan complete: {} reclaimable in {} files.",
                    format_bytes(report.total_bytes),
                    report.file_count
                ));
                let empty = report.file_count == 0;
                self.scan = Some(report);
                if self.pending_auto_clean {
                    self.pending_auto_clean = false;
                    if empty {
                        self.stamp_auto_clean();
                        self.set_status("Keep-clean check finished. Nothing reclaimable was found.");
                    } else {
                        self.start_clean("auto");
                    }
                }
            }
            WorkerMsg::ScanDone(Err(err)) => {
                self.busy = false;
                self.pending_auto_clean = false;
                self.set_error(err);
            }
            WorkerMsg::CleanDone {
                scan,
                clean,
                trigger,
            } => {
                self.busy = false;
                self.set_status(format!(
                    "Cleaned {}. Skipped {} locked files.",
                    format_bytes(clean.reclaimed_bytes),
                    clean.skipped_locked
                ));
                self.last_clean = Some(clean);
                self.scan = Some(scan);
                self.history = self.history_store.load();
                if trigger == "auto" {
                    self.stamp_auto_clean();
                }
            }
            WorkerMsg::AutoCheck { due, temp_bytes } => {
                self.auto_check_inflight = false;
                if due && !self.busy {
                    self.pending_auto_clean = true;
                    if self.start_scan() {
                        self.set_status(format!(
                            "Keep-clean threshold or schedule reached (temp {}). Scanning before automatic cleanup…",
                            format_bytes(temp_bytes)
                        ));
                    } else {
                        self.pending_auto_clean = false;
                    }
                }
            }
            WorkerMsg::TaskStatus {
                installed,
                message,
                error,
            } => {
                self.task_busy = false;
                self.task_installed = Some(installed);
                if let Some(err) = error {
                    self.set_error(err);
                } else if let Some(message) = message {
                    self.set_status(message);
                }
            }
            WorkerMsg::StartupLoaded(items) => {
                self.startup_items = items;
            }
            WorkerMsg::BloatLoaded(Ok(packages)) => {
                self.bloat_packages = packages;
            }
            WorkerMsg::BloatLoaded(Err(err)) => {
                self.set_error(err);
            }
            WorkerMsg::BloatRemoved { name, result } => {
                self.busy = false;
                match result {
                    Ok(packages) => {
                        self.bloat_packages = packages;
                        self.set_status(format!("Removed {name}."));
                    }
                    Err(err) => self.set_error(err),
                }
            }
            WorkerMsg::Failed(err) => {
                self.busy = false;
                self.task_busy = false;
                self.auto_check_inflight = false;
                self.pending_auto_clean = false;
                self.set_error(err);
            }
        }
    }

    fn select_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            if self.status_error && !self.busy && !self.task_busy {
                self.set_status("Ready.");
            }
        }
    }

    fn tab_scroll_id(&self) -> &'static str {
        match self.tab {
            Tab::Dashboard => "scroll-dashboard",
            Tab::Cleaner => "scroll-cleaner",
            Tab::Startup => "scroll-startup",
            Tab::Bloat => "scroll-bloat",
            Tab::KeepClean => "scroll-keep-clean",
            Tab::History => "scroll-history",
        }
    }

    fn stamp_auto_clean(&mut self) {
        self.config.last_auto_clean_unix = Some(chrono::Local::now().timestamp());
        self.persist_config();
    }

    fn poll_tray(&mut self, ctx: &egui::Context) {
        if !self.tray.available() && !self.tray_retry_done {
            self.tray.retry();
            self.tray_retry_done = true;
            if self.tray.available() && self.status_error {
                self.set_status("System tray icon restored.");
            }
        }
        for cmd in self.tray.poll() {
            match cmd {
                TrayCommand::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayCommand::Scan => {
                    let _ = self.start_scan();
                }
                TrayCommand::Clean => {
                    if self.scan.is_some() {
                        self.confirm_clean = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    } else {
                        let _ = self.start_scan();
                    }
                }
                TrayCommand::Quit => {
                    self.allow_exit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn maybe_auto_clean(&mut self) {
        if !self.config.auto_clean_enabled
            || self.busy
            || self.auto_check_inflight
            || self.last_auto_check.elapsed() < Duration::from_secs(30)
        {
            return;
        }
        self.last_auto_check = Instant::now();
        self.auto_check_inflight = true;
        let env = self.env.clone();
        let config = self.config.clone();
        self.spawn_job(move || {
            let temp_bytes = bga_clutterly::system::temp_usage_bytes(&env);
            let now = chrono::Local::now().timestamp();
            WorkerMsg::AutoCheck {
                due: scheduler::should_auto_clean(&config, temp_bytes, now),
                temp_bytes,
            }
        });
    }
}

impl eframe::App for OptimizerApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();
        self.poll_tray(ctx);
        if self.last_health.elapsed() >= Duration::from_secs(1) {
            self.health = self.health_monitor.refresh();
            self.last_health = Instant::now();
        }
        self.maybe_auto_clean();
        if !self.allow_exit
            && self.config.minimize_to_tray
            && self.tray.available()
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("topbar")
            .frame(theme::topbar_frame())
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new((self.logo.id(), egui::vec2(36.0, 36.0))));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(APP_NAME).size(20.0).color(CYAN).strong());
                        ui.label(RichText::new(APP_SUBTITLE).color(MUTED).small());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.busy || self.task_busy {
                            ui.spinner();
                            ui.label(RichText::new("Working…").color(AQUA).small());
                        }
                        let elevated = if self.env.is_elevated {
                            RichText::new("Administrator").color(OK)
                        } else {
                            RichText::new("Standard user").color(GOLD)
                        };
                        ui.label(elevated);
                        if !self.env.is_elevated
                            && theme::secondary_button(ui, "Restart as admin").clicked()
                        {
                            match elevate::relaunch_elevated() {
                                Ok(()) => {
                                    self.allow_exit = true;
                                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                                Err(err) => self.set_error(err),
                            }
                        }
                    });
                });
            });

        egui::Panel::left("nav")
            .resizable(false)
            .exact_size(228.0)
            .frame(theme::sidebar_frame())
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.vertical_centered(|ui| {
                    ui.add(egui::Image::new((self.logo.id(), egui::vec2(72.0, 72.0))));
                    ui.add_space(6.0);
                    ui.label(RichText::new(APP_NAME).size(18.0).color(TEXT).strong());
                    ui.label(RichText::new(APP_SUBTITLE).color(MUTED).small());
                });
                ui.add_space(16.0);
                if nav_button(ui, self.tab == Tab::Dashboard, "Dashboard") {
                    self.select_tab(Tab::Dashboard);
                }
                if nav_button(ui, self.tab == Tab::Cleaner, "Junk cleaner") {
                    self.select_tab(Tab::Cleaner);
                }
                if nav_button(ui, self.tab == Tab::Startup, "Startup") {
                    self.select_tab(Tab::Startup);
                }
                if nav_button(ui, self.tab == Tab::Bloat, "Bloatware") {
                    self.select_tab(Tab::Bloat);
                }
                if nav_button(ui, self.tab == Tab::KeepClean, "Keep PC clean") {
                    if self.tab != Tab::KeepClean {
                        self.select_tab(Tab::KeepClean);
                        self.refresh_task_status();
                    }
                }
                if nav_button(ui, self.tab == Tab::History, "History") {
                    self.select_tab(Tab::History);
                }
                ui.add_space(16.0);
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    let status_width = ui.available_width();
                    theme::elevated_card().show(ui, |ui| {
                        ui.set_min_width((status_width - 30.0).max(80.0));
                        ui.label(RichText::new("Status").color(MUTED).small());
                        ui.label(
                            RichText::new(&self.status)
                                .color(if self.status_error { theme::DANGER } else { MUTED })
                                .small(),
                        );
                    });
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            status_banner(ui, &self.status, self.status_error);
            ui.add_space(10.0);
            egui::ScrollArea::vertical()
                .id_salt(self.tab_scroll_id())
                .auto_shrink([false, false])
                .show(ui, |ui| match self.tab {
                    Tab::Dashboard => self.dashboard(ui),
                    Tab::Cleaner => self.cleaner_tab(ui),
                    Tab::Startup => self.startup_tab(ui),
                    Tab::Bloat => self.bloat_tab(ui),
                    Tab::KeepClean => self.keep_clean_tab(ui),
                    Tab::History => self.history_tab(ui),
                });
        });

        if self.confirm_clean {
            egui::Window::new("Confirm clean")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    let bytes = self.scan.as_ref().map(|s| s.total_bytes).unwrap_or(0);
                    ui.label(format!(
                        "Delete scanned junk and reclaim about {}?",
                        format_bytes(bytes)
                    ));
                    ui.label(
                        RichText::new(
                            "Documents, cookies, logins, bookmarks, and history are never touched.",
                        )
                        .color(MUTED),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if theme::secondary_button(ui, "Cancel").clicked() {
                            self.confirm_clean = false;
                        }
                        if theme::primary_button(ui, "Clean now").clicked() {
                            self.confirm_clean = false;
                            self.start_clean("gui");
                        }
                    });
                });
        }

        if let Some(pkg) = self.confirm_bloat.clone() {
            egui::Window::new("Remove bloatware")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label(format!("Remove {} for this user?", pkg.name));
                    ui.label(RichText::new("Core Windows components cannot be removed.").color(MUTED));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if theme::secondary_button(ui, "Cancel").clicked() {
                            self.confirm_bloat = None;
                        }
                        if theme::primary_button(ui, "Remove").clicked() {
                            self.confirm_bloat = None;
                            self.remove_bloat_async(pkg);
                        }
                    });
                });
        }
    }
}

impl OptimizerApp {
    fn remove_bloat_async(&mut self, pkg: BloatPackage) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.set_status(format!("Removing {}…", pkg.name));
        self.spawn_job(move || {
            let result = bloat::remove_package(&pkg).and_then(|_| bloat::list_bloat_packages());
            WorkerMsg::BloatRemoved {
                name: pkg.name,
                result,
            }
        });
    }

    fn dashboard(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "System health",
            "Live CPU, memory, disk, and lifetime space recovered.",
        );
        let cpu = (self.health.cpu_usage / 100.0).clamp(0.0, 1.0);
        let ram_pct = if self.health.ram_total_bytes == 0 {
            0.0
        } else {
            self.health.ram_used_bytes as f32 / self.health.ram_total_bytes as f32
        };
        let disk = self.health.primary_disk.clone();
        ui.columns(2, |cols| {
            metric_card(
                &mut cols[0],
                "CPU",
                &format!("{:.0}%", self.health.cpu_usage),
                "Current processor load",
                Some(cpu),
                usage_color(cpu),
            );
            metric_card(
                &mut cols[1],
                "Memory",
                &format!(
                    "{} / {}",
                    format_bytes(self.health.ram_used_bytes),
                    format_bytes(self.health.ram_total_bytes)
                ),
                &format!("{:.0}% in use", ram_pct * 100.0),
                Some(ram_pct),
                usage_color(ram_pct),
            );
        });
        ui.add_space(10.0);
        ui.columns(2, |cols| {
            if let Some(disk) = &disk {
                let disk_pct = if disk.total_bytes == 0 {
                    0.0
                } else {
                    disk.used_bytes as f32 / disk.total_bytes as f32
                };
                metric_card(
                    &mut cols[0],
                    "Disk",
                    &format!("{} free", format_bytes(disk.available_bytes)),
                    &format!("{} total on {}", format_bytes(disk.total_bytes), disk.mount),
                    Some(disk_pct),
                    usage_color(disk_pct),
                );
            }
            metric_card(
                &mut cols[1],
                "Lifetime reclaimed",
                &format_bytes(self.history.total_reclaimed()),
                "Space recovered across cleaning runs",
                None,
                GOLD,
            );
        });

        ui.add_space(8.0);
        full_card(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled_ui(!self.busy, |ui| theme::primary_button(ui, "Scan"))
                    .inner
                    .clicked()
                {
                    let _ = self.start_scan();
                }
                let can_clean = !self.busy && self.scan.as_ref().map(|s| s.file_count > 0).unwrap_or(false);
                if ui
                    .add_enabled_ui(can_clean, |ui| theme::primary_button(ui, "Clean"))
                    .inner
                    .clicked()
                {
                    self.confirm_clean = true;
                }
                if self.busy {
                    ui.spinner();
                    ui.label(RichText::new("Working…").color(AQUA));
                }
            });

            ui.add_space(8.0);
            if let Some(scan) = &self.scan {
                ui.label(format!(
                    "Last scan found {} across {} files.",
                    format_bytes(scan.total_bytes),
                    scan.file_count
                ));
                ui.add_space(6.0);
                for category in &scan.categories {
                    let row_width = ui.available_width();
                    theme::elevated_card().show(ui, |ui| {
                        ui.set_min_width((row_width - 30.0).max(120.0));
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&category.name).color(TEXT).strong());
                            ui.label(RichText::new(format_bytes(category.total_bytes)).color(CYAN));
                            ui.label(
                                RichText::new(format!("{} files", category.file_count)).color(MUTED),
                            );
                            if category.needs_elevation {
                                admin_badge(ui);
                            }
                        });
                    });
                    ui.add_space(6.0);
                }
            } else {
                ui.label(RichText::new("Run a scan to see reclaimable junk by category.").color(MUTED));
            }
        });
    }

    fn cleaner_tab(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "Junk & cache cleaner",
            "Scan first. Cleaning always uses the last scan results and skips locked files.",
        );
        ui.horizontal(|ui| {
            if ui
                .add_enabled_ui(!self.busy, |ui| theme::primary_button(ui, "Scan"))
                .inner
                .clicked()
            {
                let _ = self.start_scan();
            }
            if ui
                .add_enabled_ui(!self.busy && self.scan.is_some(), |ui| {
                    theme::primary_button(ui, "Clean selected")
                })
                .inner
                .clicked()
            {
                self.confirm_clean = true;
            }
        });
        ui.add_space(8.0);

        let mut changed = false;
        for spec in categories::catalog() {
            let mut enabled = self.config.category_enabled(spec.id);
            full_card(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut enabled, "").changed() {
                        changed = true;
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(spec.name).color(TEXT).strong());
                            if spec.requires_admin {
                                admin_badge(ui);
                            } else {
                                safe_badge(ui);
                            }
                            if spec.optional {
                                optional_badge(ui);
                            }
                        });
                        ui.label(RichText::new(spec.description).color(MUTED).small());
                    });
                    if let Some(scan) = &self.scan {
                        if let Some(found) = scan.categories.iter().find(|c| c.id == spec.id) {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "{} · {} files",
                                        format_bytes(found.total_bytes),
                                        found.file_count
                                    ))
                                    .color(CYAN),
                                );
                            });
                        }
                    }
                });
            });
            ui.add_space(8.0);
            if changed {
                self.config.set_category_enabled(spec.id, enabled);
            }
        }
        if changed {
            self.persist_config();
        }
    }

    fn startup_tab(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "Startup items",
            "Disable items reversibly. Machine-wide entries need administrator rights.",
        );
        if theme::secondary_button(ui, "Refresh").clicked() {
            self.refresh_startup_async();
        }
        ui.add_space(8.0);
        let items = self.startup_items.clone();
        if items.is_empty() {
            ui.label(RichText::new("No startup items were found.").color(MUTED));
        }
        for item in items {
            full_card(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut enabled = item.enabled;
                    let can_toggle = !item.requires_admin || self.env.is_elevated || !cfg!(windows);
                    if ui
                        .add_enabled(can_toggle, egui::Checkbox::new(&mut enabled, &item.name))
                        .changed()
                    {
                        match startup::set_startup_enabled(&self.env, &item, enabled) {
                            Ok(()) => {
                                self.set_status(format!(
                                    "{} {}.",
                                    if enabled { "Enabled" } else { "Disabled" },
                                    item.name
                                ));
                                self.refresh_startup_async();
                            }
                            Err(err) => self.set_error(err),
                        }
                    }
                    theme::badge(ui, item.hive.label(), theme::CARD_ELEVATED, MUTED);
                    if item.requires_admin {
                        admin_badge(ui);
                    } else {
                        safe_badge(ui);
                    }
                });
                ui.label(RichText::new(&item.command).color(MUTED).small());
            });
            ui.add_space(8.0);
        }
    }

    fn bloat_tab(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "Preinstalled bloatware",
            "Only allowlisted optional packages are shown. Store, shell, and runtime packages stay protected.",
        );
        if theme::secondary_button(ui, "Refresh").clicked() {
            self.refresh_bloat_async();
        }
        ui.add_space(8.0);
        if self.bloat_packages.is_empty() {
            ui.label(RichText::new("No allowlisted bloatware packages were found.").color(MUTED));
        }
        let packages = self.bloat_packages.clone();
        for pkg in packages {
            full_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&pkg.name).color(TEXT).strong());
                        ui.label(RichText::new(&pkg.version).color(MUTED).small());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::secondary_button(ui, "Remove").clicked() {
                            self.confirm_bloat = Some(pkg.clone());
                        }
                    });
                });
            });
            ui.add_space(8.0);
        }
    }

    fn keep_clean_tab(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "Keep PC clean",
            "Automatically scan and clean when a schedule is due or temp folders grow past a threshold.",
        );

        full_card(ui, |ui| {
            ui.label(RichText::new("Automation").color(TEXT).strong());
            ui.add_space(6.0);
            let mut dirty = false;
            let auto_changed = ui
                .checkbox(
                    &mut self.config.auto_clean_enabled,
                    "Enable background auto-clean",
                )
                .changed();
            dirty |= auto_changed;
            if auto_changed && self.config.auto_clean_enabled && self.config.last_auto_clean_unix.is_none()
            {
                self.config.last_auto_clean_unix = Some(chrono::Local::now().timestamp());
            }
            dirty |= ui
                .checkbox(
                    &mut self.config.minimize_to_tray,
                    "Minimize to the system tray on close",
                )
                .changed();
            dirty |= ui
                .checkbox(
                    &mut self.config.start_with_windows,
                    "Also run a clean at Windows logon",
                )
                .changed();

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Schedule").color(MUTED));
                egui::ComboBox::from_id_salt("schedule")
                    .selected_text(match self.config.schedule {
                        ScheduleKind::Daily => "Daily",
                        ScheduleKind::Weekly => "Weekly",
                        ScheduleKind::IntervalHours => "Every N hours",
                    })
                    .show_ui(ui, |ui| {
                        dirty |= ui
                            .selectable_value(&mut self.config.schedule, ScheduleKind::Daily, "Daily")
                            .changed();
                        dirty |= ui
                            .selectable_value(
                                &mut self.config.schedule,
                                ScheduleKind::Weekly,
                                "Weekly",
                            )
                            .changed();
                        dirty |= ui
                            .selectable_value(
                                &mut self.config.schedule,
                                ScheduleKind::IntervalHours,
                                "Every N hours",
                            )
                            .changed();
                    });
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Interval hours").color(MUTED));
                dirty |= ui
                    .add(egui::DragValue::new(&mut self.config.interval_hours).range(1..=168))
                    .changed();
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Auto-clean when temp exceeds (MB)").color(MUTED));
                dirty |= ui
                    .add(egui::DragValue::new(&mut self.config.size_threshold_mb).range(16..=102400))
                    .changed();
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Delete Windows logs older than (days)").color(MUTED));
                dirty |= ui
                    .add(egui::DragValue::new(&mut self.config.log_max_age_days).range(1..=90))
                    .changed();
            });
            if dirty {
                self.persist_config();
            }
        });

        ui.add_space(10.0);
        full_card(ui, |ui| {
            ui.label(RichText::new("Windows Task Scheduler").color(TEXT).strong());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled_ui(!self.task_busy, |ui| {
                        theme::primary_button(ui, "Install scheduled task")
                    })
                    .inner
                    .clicked()
                {
                    self.install_task_async();
                }
                if ui
                    .add_enabled_ui(!self.task_busy, |ui| {
                        theme::secondary_button(ui, "Remove scheduled task")
                    })
                    .inner
                    .clicked()
                {
                    self.remove_task_async();
                }
                if self.task_busy {
                    ui.spinner();
                }
            });
            ui.add_space(6.0);
            match self.task_installed {
                Some(true) => {
                    ui.label(RichText::new("A scheduled auto-clean task is installed.").color(OK));
                }
                Some(false) => {
                    ui.label(RichText::new("No scheduled task is installed yet.").color(MUTED));
                }
                None => {
                    ui.label(RichText::new("Checking scheduled task status…").color(MUTED));
                }
            }
        });

        ui.add_space(10.0);
        full_card(ui, |ui| {
            ui.label(RichText::new("Tray and storage").color(TEXT).strong());
            ui.add_space(6.0);
            if self.tray.available() {
                ui.label(RichText::new("System tray icon is active.").color(OK));
            } else if cfg!(windows) {
                ui.label(
                    RichText::new(
                        "System tray is unavailable. Closing the window will quit the app.",
                    )
                    .color(GOLD),
                );
            } else {
                ui.label(
                    RichText::new("System tray integration is available on Windows.").color(MUTED),
                );
            }
            ui.label(
                RichText::new(format!(
                    "Settings, history, and error.log are stored in {}.",
                    paths::data_dir().display()
                ))
                .color(MUTED)
                .small(),
            );
        });
    }

    fn history_tab(&mut self, ui: &mut egui::Ui) {
        page_header(
            ui,
            "Cleaning history",
            "Review previous scan-and-clean runs and lifetime space recovered.",
        );
        full_card(ui, |ui| {
            ui.label(RichText::new("Lifetime reclaimed").color(MUTED).small());
            ui.label(
                RichText::new(format_bytes(self.history.total_reclaimed()))
                    .size(24.0)
                    .color(GOLD)
                    .strong(),
            );
            if theme::secondary_button(ui, "Reload").clicked() {
                self.history = self.history_store.load();
            }
        });
        ui.add_space(10.0);
        if self.history.entries.is_empty() {
            ui.label(RichText::new("No cleaning runs have been recorded yet.").color(MUTED));
        }
        for entry in self.history.entries.iter().rev() {
            full_card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&entry.timestamp).color(TEXT));
                    theme::badge(ui, &entry.trigger, theme::CARD_ELEVATED, SAPPHIRE);
                    ui.label(RichText::new(format_bytes(entry.reclaimed_bytes)).color(GOLD).strong());
                });
                ui.label(
                    RichText::new(format!(
                        "{} deleted · {} locked skipped · {} blocked by safety",
                        entry.deleted_files, entry.skipped_locked, entry.skipped_unsafe
                    ))
                    .color(MUTED)
                    .small(),
                );
            });
            ui.add_space(8.0);
        }
    }
}

fn load_logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let (rgba, width, height) = bga_clutterly::icon::rgba();
    let image = egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba);
    ctx.load_texture("bga-clutterly-logo", image, egui::TextureOptions::LINEAR)
}

pub fn run() -> eframe::Result {
    let (rgba, width, height) = bga_clutterly::icon::rgba_resized(Some(256));
    let icon = egui::IconData {
        rgba,
        width,
        height,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([960.0, 640.0])
            .with_title(APP_NAME)
            .with_icon(icon),
        renderer: eframe::Renderer::Glow,
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(OptimizerApp::new(cc)))),
    )
}
