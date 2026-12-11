use eframe::egui;

use crate::process::FINISHED;

#[derive(PartialEq, Eq, Debug)]
pub(super) struct Current {
    pub device: String,
    pub version: String,
}

#[derive(Default, PartialEq, Eq, Debug)]
pub(super) struct Versions {
    pub bundle: Option<String>,
    pub built_at: Option<String>,
    pub current: Vec<Current>,
}

#[derive(PartialEq, Eq, Debug)]
pub(super) enum Answer {
    Pending,
    Update,
    Cancel,
}

pub(super) struct Confirm {
    pub versions: Versions,
    pub force: bool,
}

pub(super) fn parse(logs: &[String]) -> Versions {
    let mut versions = Versions::default();
    for line in logs {
        if let Some(version) = line.strip_prefix("bundle = ") {
            versions.bundle = Some(version.to_string());
        } else if let Some(built_at) = line.strip_prefix("built_at = ") {
            versions.built_at = Some(built_at.to_string());
        } else if let Some((device, version)) = line.split_once(": now = ")
            && device.starts_with("device ")
        {
            versions.current.push(Current {
                device: device.to_string(),
                version: version.to_string(),
            });
        }
    }
    versions
}

pub(super) fn outcome(logs: &[String]) -> Result<Versions, String> {
    if logs.last().map(String::as_str) != Some(FINISHED) {
        return Err("reading the current firmware versions failed; see the log below".to_string());
    }
    let versions = parse(logs);
    if versions.current.is_empty() {
        return Err("no device reported its firmware version; see the log below".to_string());
    }
    Ok(versions)
}

impl Confirm {
    fn target(&self) -> Option<&str> {
        let target = self.versions.bundle.as_deref()?;
        (self.force
            || self
                .versions
                .current
                .iter()
                .any(|current| current.version != target))
        .then_some(target)
    }

    pub(super) fn ui(&self, ui: &egui::Ui) -> Answer {
        let mut answer = Answer::Pending;
        let target = self.target();
        let modal =
            egui::Modal::new(egui::Id::unique("firmware-update-confirm")).show(ui.ctx(), |ui| {
                ui.set_width(460.0);
                ui.heading("Update the firmware?");
                ui.add_space(4.0);
                if let Some(bundle) = &self.versions.bundle {
                    match &self.versions.built_at {
                        Some(built_at) => ui.label(format!("bundle: v{bundle} (built {built_at})")),
                        None => ui.label(format!("bundle: v{bundle}")),
                    };
                }
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        egui::Grid::new("firmware-update-confirm-grid")
                            .num_columns(3)
                            .spacing([12.0, 4.0])
                            .striped(true)
                            .show(ui, |ui| {
                                for current in &self.versions.current {
                                    ui.label(&current.device);
                                    ui.monospace(&current.version);
                                    match target {
                                        Some(target) => ui.monospace(format!("-> {target}")),
                                        None => ui.weak("(unchanged)"),
                                    };
                                    ui.end_row();
                                }
                            });
                    });
                if target.is_none() {
                    ui.add_space(4.0);
                    ui.weak(
                        "every device already runs the bundle version; nothing will be flashed",
                    );
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Update").clicked() {
                        answer = Answer::Update;
                    }
                    if ui.button("Cancel").clicked() {
                        answer = Answer::Cancel;
                    }
                });
            });
        if answer == Answer::Pending && modal.should_close() {
            answer = Answer::Cancel;
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logs(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|l| (*l).to_string()).collect()
    }

    fn current(device: &str, version: &str) -> Current {
        Current {
            device: device.to_string(),
            version: version.to_string(),
        }
    }

    #[test]
    fn the_check_output_is_read_into_bundle_and_device_versions() {
        let versions = parse(&logs(&[
            "bundle = 0.2.0",
            "built_at = 2026-12-07 00:00:00 UTC",
            "  [connect to the devices] attempt 1/6 failed: timeout",
            "device 0: now = 0.1.0",
            "device 1: now = mixed",
            "[process finished]",
        ]));
        assert_eq!(
            versions,
            Versions {
                bundle: Some("0.2.0".to_string()),
                built_at: Some("2026-12-07 00:00:00 UTC".to_string()),
                current: vec![current("device 0", "0.1.0"), current("device 1", "mixed")],
            }
        );
    }

    #[test]
    fn only_a_finished_check_that_reported_a_device_opens_the_dialog() {
        assert!(
            outcome(&logs(&[
                "bundle = 0.3.0",
                "device 0: now = 0.3.0",
                "[process finished]",
            ]))
            .is_ok()
        );
        assert!(
            outcome(&logs(&[
                "device 0: now = 0.3.0",
                "[process exited with code 1]",
            ]))
            .is_err()
        );
        assert!(outcome(&logs(&["bundle = 0.3.0", "[process finished]"])).is_err());
    }

    #[test]
    fn every_device_is_rewritten_once_one_of_them_differs() {
        let confirm = Confirm {
            versions: parse(&logs(&[
                "bundle = 0.3.0",
                "device 0: now = 0.3.0",
                "device 1: now = mixed",
            ])),
            force: false,
        };
        assert_eq!(confirm.target(), Some("0.3.0"));
    }

    #[test]
    fn devices_on_the_bundle_version_are_unchanged_unless_forced() {
        let mut confirm = Confirm {
            versions: parse(&logs(&[
                "bundle = 0.3.0",
                "device 0: now = 0.3.0",
                "device 1: now = 0.3.0",
            ])),
            force: false,
        };
        assert_eq!(confirm.target(), None);
        confirm.force = true;
        assert_eq!(confirm.target(), Some("0.3.0"));
    }

    #[test]
    fn the_dialog_waits_until_a_button_is_pressed() {
        let confirm = Confirm {
            versions: parse(&logs(&["bundle = 0.2.0", "device 0: now = 0.1.0"])),
            force: false,
        };
        egui::__run_test_ui(|ui| assert_eq!(confirm.ui(ui), Answer::Pending));
    }
}
