use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::process::ManagedProcess;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SimulatorConfig {
    pub port: u16,
}

impl Default for SimulatorConfig {
    fn default() -> Self {
        Self {
            port: tixel_protocol::TIXEL_UDP_PORT,
        }
    }
}

impl SimulatorConfig {
    fn args(&self) -> Vec<String> {
        vec!["--port".to_string(), self.port.to_string()]
    }
}

#[derive(Default)]
pub(crate) struct SimulatorPanel {
    pub config: SimulatorConfig,
    proc: Option<ManagedProcess>,
    error: Option<String>,
}

impl SimulatorPanel {
    pub(crate) fn pump(&mut self) {
        if let Some(proc) = &mut self.proc {
            proc.pump();
        }
    }

    pub(crate) fn is_running(&self) -> bool {
        self.proc.as_ref().is_some_and(ManagedProcess::is_running)
    }

    pub(crate) fn ui(&mut self, ui: &mut egui::Ui) {
        let running = self.is_running();

        egui::Grid::new("simulator-config")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                ui.label("UDP port");
                ui.add_enabled(
                    !running,
                    egui::DragValue::new(&mut self.config.port).range(1..=65535),
                );
                ui.end_row();
            });

        ui.weak(if self.config.port == tixel_protocol::TIXEL_UDP_PORT {
            "connect the client with the interface `loopback`".to_string()
        } else {
            format!(
                "connect the client with the interface `loopback:{}`",
                self.config.port
            )
        });

        ui.separator();

        ui.horizontal(|ui| {
            if ui
                .add_enabled(!running, egui::Button::new("Start"))
                .clicked()
            {
                self.start();
            }
            if ui.add_enabled(running, egui::Button::new("Stop")).clicked() {
                self.proc = None;
            }
            ui.label(if running { "running" } else { "stopped" });
        });

        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }

        ui.separator();
        super::log_view(ui, self.proc.as_ref().map(|p| p.logs().iter()));
    }

    fn start(&mut self) {
        self.error = None;
        match super::spawn_tool("tixel-simulator", &self.config.args()) {
            Ok(proc) => self.proc = Some(proc),
            Err(e) => self.error = Some(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config_names_the_udp_port() {
        assert_eq!(SimulatorConfig::default().args(), ["--port", "34997"]);
    }
}
