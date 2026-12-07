mod confirm;

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::process::ManagedProcess;

use confirm::{Answer, Confirm};

const BIN: &str = "tixel-firmware-updater";

#[derive(PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct FirmwareConfig {
    pub bundle: String,
    pub units: usize,
    pub interface: String,
    pub force: bool,
}

impl Default for FirmwareConfig {
    fn default() -> Self {
        Self {
            bundle: String::new(),
            units: 1,
            interface: String::new(),
            force: false,
        }
    }
}

impl FirmwareConfig {
    fn args(&self) -> Result<Vec<String>, String> {
        let bundle = self.bundle.trim();
        if bundle.is_empty() {
            return Err("select a firmware bundle (.txlfw)".to_string());
        }
        let mut args = vec![
            bundle.to_string(),
            "--units".to_string(),
            self.units.to_string(),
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
    }

    pub(crate) fn is_running(&self) -> bool {
        self.proc.as_ref().is_some_and(ManagedProcess::is_running)
    }

    pub(crate) fn ui(&mut self, ui: &mut egui::Ui) {
        let running = self.is_running();
        let locked = running || matches!(self.phase, Phase::Confirm(_));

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
                Phase::Idle => "idle",
                Phase::Check => "reading the current firmware versions...",
                Phase::Confirm(_) => "waiting for confirmation",
                Phase::Update => "updating",
            });
        });

        if let Some(error) = self.error.as_ref().or(args.as_ref().err()) {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }

        ui.separator();
        super::log_view(ui, self.proc.as_ref());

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
                ui.label("Bundle");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.config.bundle)
                            .hint_text("path to a .txlfw file")
                            .desired_width(360.0),
                    );
                    if ui.button("Browse...").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Tixel firmware bundle", &["txlfw"])
                            .pick_file()
                    {
                        self.config.bundle = path.display().to_string();
                    }
                });
                ui.end_row();

                ui.label("Units");
                ui.add(egui::DragValue::new(&mut self.config.units).range(1..=128));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_bundle_means_nothing_to_update() {
        assert!(FirmwareConfig::default().args().is_err());
        let config = FirmwareConfig {
            bundle: "   ".to_string(),
            ..FirmwareConfig::default()
        };
        assert!(config.args().is_err());
    }

    #[test]
    fn only_the_given_options_are_passed() {
        let config = FirmwareConfig {
            bundle: " fw.txlfw ".to_string(),
            units: 5,
            ..FirmwareConfig::default()
        };
        assert_eq!(config.args().unwrap(), ["fw.txlfw", "--units", "5"]);

        let config = FirmwareConfig {
            interface: " eth0 ".to_string(),
            force: true,
            ..config
        };
        assert_eq!(
            config.args().unwrap(),
            ["fw.txlfw", "--units", "5", "--interface", "eth0", "--force"]
        );
    }

    #[test]
    fn the_check_runs_on_the_same_connection_without_force() {
        let config = FirmwareConfig {
            bundle: "fw.txlfw".to_string(),
            interface: "eth0".to_string(),
            force: true,
            ..FirmwareConfig::default()
        };
        assert_eq!(
            config.check_args().unwrap(),
            ["fw.txlfw", "--units", "1", "--interface", "eth0", "--check"]
        );
        assert!(FirmwareConfig::default().check_args().is_err());
    }

    #[test]
    fn a_partial_saved_config_loads_with_defaults() {
        let config: FirmwareConfig = serde_json::from_str(r#"{"bundle":"a.txlfw"}"#).unwrap();
        assert_eq!(
            config,
            FirmwareConfig {
                bundle: "a.txlfw".to_string(),
                ..FirmwareConfig::default()
            }
        );
    }
}
