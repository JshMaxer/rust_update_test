use eframe::egui;
use std::sync::mpsc::{self, Receiver};
use std::thread;

const OWNER: &str = "JshMaxer";
const REPO: &str = "rust_update_test";

enum CheckResult {
    UpToDate(String),
    UpdateAvailable { latest: String, url: String },
    Error(String),
}

struct UpdateApp {
    status: String,
    latest_url: Option<String>,
    checking: bool,
    rx: Option<Receiver<CheckResult>>,
}

impl Default for UpdateApp {
    fn default() -> Self {
        Self {
            status: "Click the button to check GitHub.".to_string(),
            latest_url: None,
            checking: false,
            rx: None,
        }
    }
}

impl UpdateApp {
    fn start_check(&mut self) {
        if self.checking {
            return;
        }
        self.checking = true;
        self.status = "Checking GitHub...".to_string();
        self.latest_url = None;

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        thread::spawn(move || {
            let _ = tx.send(fetch_latest_release());
        });
    }

    fn open_update(&mut self, url: &str) {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
        self.status = "Opened release page in browser.".to_string();
    }
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let start = json.find(&needle)? + needle.len();
    let rest = json[start..].trim_start().strip_prefix(':')?.trim_start();
    let after_quote = rest.strip_prefix('"')?;
    let end = after_quote.find('"')?;
    Some(after_quote[..end].to_string())
}

fn fetch_latest_release() -> CheckResult {
    let url = format!("https://api.github.com/repos/{OWNER}/{REPO}/releases/latest");
    let client = reqwest::blocking::Client::new();

    let resp = match client
        .get(url)
        .header("User-Agent", format!("{REPO}-updater"))
        .send()
    {
        Ok(r) => r,
        Err(e) => return CheckResult::Error(format!("Network error: {e}")),
    };

    let body = match resp.error_for_status().and_then(|r| r.text()) {
        Ok(text) => text,
        Err(e) => return CheckResult::Error(format!("GitHub API error: {e}")),
    };

    let tag = match extract_json_string(&body, "tag_name") {
        Some(t) => t,
        None => return CheckResult::Error("Missing tag_name in response".to_string()),
    };
    let html_url = extract_json_string(&body, "html_url")
        .unwrap_or_else(|| format!("https://github.com/{OWNER}/{REPO}/releases"));

    let current = env!("CARGO_PKG_VERSION").trim_start_matches('v');
    let latest = tag.trim_start_matches('v');

    if latest != current {
        CheckResult::UpdateAvailable {
            latest: tag,
            url: html_url,
        }
    } else {
        CheckResult::UpToDate(tag)
    }
}

impl eframe::App for UpdateApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        if let Some(rx) = &self.rx {
            if let Ok(result) = rx.try_recv() {
                self.checking = false;
                self.rx = None;
                match result {
                    CheckResult::UpToDate(tag) => {
                        self.status = format!("Up to date ({tag})");
                        self.latest_url = None;
                    }
                    CheckResult::UpdateAvailable { latest, url } => {
                        self.status = format!("Update available: {latest}");
                        self.latest_url = Some(url);
                    }
                    CheckResult::Error(err) => {
                        self.status = err;
                        self.latest_url = None;
                    }
                }
            }
        }

        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(
                egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                    .size(48.0)
                    .strong(),
            );
            ui.add_space(24.0);

            let has_update = self.latest_url.is_some();
            let btn_text = if self.checking {
                "Checking..."
            } else if has_update {
                "Update"
            } else {
                "Check for Updates"
            };

            if ui
                .add_enabled(
                    !self.checking,
                    egui::Button::new(btn_text).min_size(egui::vec2(180.0, 42.0)),
                )
                .clicked()
            {
                if let Some(url) = self.latest_url.clone() {
                    self.open_update(&url);
                } else {
                    self.start_check();
                }
            }

            ui.add_space(16.0);
            ui.label(&self.status);
        });

        if self.checking {
            ctx.request_repaint();
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "Rust Update Test",
        options,
        Box::new(|_cc| Ok(Box::new(UpdateApp::default()))),
    )
}