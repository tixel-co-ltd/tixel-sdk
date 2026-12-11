mod confirm;

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::process::ManagedProcess;

use confirm::{Answer, Confirm};

const BIN: &str = "tixel-firmware-updater";

#[derive(PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FirmwareConfig {
    pub version: Option<String>,
    #[serde(alias = "units")]
    pub devices: usize,
    pub interface: String,
    pub force: bool,
}

impl Default for FirmwareConfig {
    fn default() -> Self {
        Self {
            version: None,
            devices: 1,
            interface: String::new(),
            force: false,
        }
    }
}

impl FirmwareConfig {
    fn args(&self) -> Result<Vec<String>, String> {
        let version = self
            .version
            .clone()
            .ok_or_else(|| "select a firmware version".to_string())?;
        let mut args = vec![
            "--version".to_string(),
            version,
            "--devices".to_string(),
            self.devices.to_string(),
        ];
        let interface = self.interface.trim();
        if !interface.is_empty() {
            args.push("--interface".to_string());
            args.push(interface.to_string());
        }
        if self.force {
            args.push("--force".to_string());
        }
        Ok(args)
    }

    fn check_args(&self) -> Result<Vec<String>, String> {
        let mut args = self.args()?;
        args.retain(|arg| arg != "--force");
        args.push("--check".to_string());
        Ok(args)
    }
}

#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    Check,
    Confirm(Confirm),
    Update,
}

#[derive(Default)]
pub(crate) struct FirmwarePanel {
    pub config: FirmwareConfig,
    phase: Phase,
    proc: Option<ManagedProcess>,
    list_proc: Option<ManagedProcess>,
    versions: Vec<String>,
    listed: bool,
    error: Option<String>,
}

impl FirmwarePanel {
    pub(crate) fn pump(&mut self) {
        let finished = self.proc.as_mut().is_some_and(|proc| {
            proc.pump();
            !proc.is_running()
        });
        if finished {
            match self.phase {
                Phase::Check => self.finish_check(),
                Phase::Update => self.phase = Phase::Idle,
                Phase::Idle | Phase::Confirm(_) => {}
            }
        }
        if let Some(list) = &mut self.list_proc {
            list.pump();
            if !list.is_running() {
                self.finish_list();
            }
        }
    }

    pub(crate) fn is_running(&self) -> bool {
        self.proc.as_ref().is_some_and(ManagedProcess::is_running)
            || self
                .list_proc
                .as_ref()
                .is_some_and(ManagedProcess::is_running)
    }

    pub(crate) fn ui(&mut self, ui: &mut egui::Ui) {
        if !self.listed {
            self.listed = true;
            self.refresh_versions();
        }

        let running = self.proc.as_ref().is_some_and(ManagedProcess::is_running);
        let listing = self.list_proc.is_some();
        let locked = running || listing || matches!(self.phase, Phase::Confirm(_));

        ui.add_enabled_ui(!locked, |ui| self.config_ui(ui));

        ui.separator();

        let args = self.config.args();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!locked && args.is_ok(), egui::Button::new("Update"))
                .clicked()
            {
                self.start_check();
            }
            if ui.add_enabled(running, egui::Button::new("Stop")).clicked() {
                self.stop();
            }
            ui.label(match self.phase {
                Phase::Idle if listing => "fetching the released versions...",
                Phase::Idle => "idle",
                Phase::Check => {
                    "downloading the bundle and reading the current firmware versions..."
                }
                Phase::Confirm(_) => "waiting for confirmation",
                Phase::Update => "updating",
            });
        });

        if let Some(error) = self.error.as_ref().or(args.as_ref().err()) {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }

        ui.separator();
        let logs = self.proc.as_ref().map(ManagedProcess::logs);
        if let Some((percent, status)) = logs.and_then(|l| l.iter().rev().find_map(|l| progress(l)))
        {
            ui.add(
                egui::ProgressBar::new(f32::from(percent) / 100.0)
                    .show_percentage()
                    .text(format!("{percent}% {status}")),
            );
        }
        super::log_view(ui, logs.map(|l| l.iter().filter(|l| progress(l).is_none())));

        self.confirm_ui(ui);
    }

    fn confirm_ui(&mut self, ui: &egui::Ui) {
        let answer = match &self.phase {
            Phase::Confirm(confirm) => confirm.ui(ui),
            Phase::Idle | Phase::Check | Phase::Update => Answer::Pending,
        };
        match answer {
            Answer::Update => self.start_update(),
            Answer::Cancel => self.phase = Phase::Idle,
            Answer::Pending => {}
        }
    }

    fn config_ui(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("firmware-config")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("Version");
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("firmware-version")
                        .selected_text(self.config.version.as_deref().unwrap_or("(select)"))
                        .show_ui(ui, |ui| {
                            for v in &self.versions {
                                ui.selectable_value(&mut self.config.version, Some(v.clone()), v);
                            }
                        });
                    if ui.button("Refresh").clicked() {
                        self.refresh_versions();
                    }
                });
                ui.end_row();

                ui.label("Devices");
                ui.add(egui::DragValue::new(&mut self.config.devices).range(1..=128));
                ui.end_row();

                ui.label("Interface");
                ui.add(
                    egui::TextEdit::singleline(&mut self.config.interface)
                        .hint_text("auto")
                        .desired_width(240.0),
                );
                ui.end_row();

                ui.label("Force");
                ui.checkbox(
                    &mut self.config.force,
                    "update even if the version already matches",
                );
                ui.end_row();
            });
    }

    fn refresh_versions(&mut self) {
        self.error = None;
        match super::spawn_tool(BIN, &["--list".to_string()]) {
            Ok(proc) => self.list_proc = Some(proc),
            Err(e) => self.error = Some(e),
        }
    }

    fn finish_list(&mut self) {
        let logs = self.list_proc.take().map_or_default(|p| p.logs().to_vec());
        self.versions = released_versions(&logs);
        if self.versions.is_empty() {
            self.error = Some(list_error(&logs));
        } else if self.config.version.is_none() {
            self.config.version = self.versions.first().cloned();
        }
    }

    fn start_check(&mut self) {
        match self.config.check_args() {
            Ok(args) => self.spawn(&args, Phase::Check),
            Err(e) => self.error = Some(e),
        }
    }

    fn finish_check(&mut self) {
        self.phase = Phase::Idle;
        let logs = self.proc.as_ref().map_or(&[][..], ManagedProcess::logs);
        match confirm::outcome(logs) {
            Ok(versions) => {
                self.phase = Phase::Confirm(Confirm {
                    versions,
                    force: self.config.force,
                });
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn start_update(&mut self) {
        self.phase = Phase::Idle;
        match self.config.args() {
            Ok(args) => self.spawn(&args, Phase::Update),
            Err(e) => self.error = Some(e),
        }
    }

    fn spawn(&mut self, args: &[String], phase: Phase) {
        self.error = None;
        match super::spawn_tool(BIN, args) {
            Ok(proc) => {
                self.proc = Some(proc);
                self.phase = phase;
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn stop(&mut self) {
        if let Some(proc) = &mut self.proc {
            proc.kill();
            proc.pump();
        }
        self.phase = Phase::Idle;
    }
}

fn progress(line: &str) -> Option<(u8, &str)> {
    let (percent, status) = line.strip_prefix('[')?.split_once("%] ")?;
    Some((percent.trim_start().parse().ok()?, status))
}

fn released_versions(logs: &[String]) -> Vec<String> {
    logs.iter()
        .filter(|l| l.as_bytes().first().is_some_and(u8::is_ascii_digit))
        .cloned()
        .collect()
}

fn list_error(logs: &[String]) -> String {
    let cause: Vec<&str> = logs
        .iter()
        .skip_while(|l| !l.starts_with("Error: "))
        .map(|l| l.trim().trim_start_matches("Error: "))
        .filter(|l| !l.is_empty() && *l != "Caused by:" && !l.starts_with("[process"))
        .collect();
    if cause.is_empty() {
        "no firmware release was found".to_string()
    } else {
        format!(
            "failed to fetch the released versions: {}",
            cause.join(": ")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_version_means_nothing_to_update() {
        assert!(FirmwareConfig::default().args().is_err());
    }

    #[test]
    fn only_the_given_options_are_passed() {
        let config = FirmwareConfig {
            version: Some("0.1.0".to_string()),
            devices: 5,
            ..FirmwareConfig::default()
        };
        assert_eq!(
            config.args().unwrap(),
            ["--version", "0.1.0", "--devices", "5"]
        );

        let config = FirmwareConfig {
            interface: " eth0 ".to_string(),
            force: true,
            ..config
        };
        assert_eq!(
            config.args().unwrap(),
            [
                "--version",
                "0.1.0",
                "--devices",
                "5",
                "--interface",
                "eth0",
                "--force"
            ]
        );
    }

    #[test]
    fn the_check_runs_on_the_same_connection_without_force() {
        let config = FirmwareConfig {
            version: Some("0.1.0".to_string()),
            interface: "eth0".to_string(),
            force: true,
            ..FirmwareConfig::default()
        };
        assert_eq!(
            config.check_args().unwrap(),
            [
                "--version",
                "0.1.0",
                "--devices",
                "1",
                "--interface",
                "eth0",
                "--check"
            ]
        );
        assert!(FirmwareConfig::default().check_args().is_err());
    }

    #[test]
    fn a_config_saved_with_a_bundle_path_loads_with_defaults() {
        let config: FirmwareConfig =
            serde_json::from_str(r#"{"bundle":"a.txlfw","units":3}"#).unwrap();
        assert_eq!(
            config,
            FirmwareConfig {
                devices: 3,
                ..FirmwareConfig::default()
            }
        );
    }

    #[test]
    fn progress_lines_are_told_apart_from_the_log() {
        assert_eq!(
            progress("[  5%] Step 1/2: writing the firmware"),
            Some((5, "Step 1/2: writing the firmware"))
        );
        assert_eq!(progress("[100%] done"), Some((100, "done")));
        assert_eq!(progress("[process finished]"), None);
        assert_eq!(progress("Error: [x%] y"), None);
    }

    #[test]
    fn only_version_lines_of_the_list_output_are_offered() {
        let logs = ["0.2.0", "0.1.0", "[process finished]"].map(String::from);
        assert_eq!(released_versions(&logs), ["0.2.0", "0.1.0"]);
    }

    #[test]
    fn a_failed_list_reports_the_root_cause() {
        let logs = [
            "Error: failed to download https://api.github.com/x",
            "",
            "Caused by:",
            "    http status: 403",
            "[process exited with code 1]",
        ]
        .map(String::from);
        assert_eq!(
            list_error(&logs),
            "failed to fetch the released versions: failed to download https://api.github.com/x: http status: 403"
        );
        assert_eq!(
            list_error(&["[process finished]".to_string()]),
            "no firmware release was found"
        );
    }
}
