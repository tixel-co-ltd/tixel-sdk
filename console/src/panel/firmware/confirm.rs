use eframe::egui;

use crate::process::FINISHED;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    Gateway,
    Array,
}

impl Part {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "Gateway" => Some(Self::Gateway),
            "Array" => Some(Self::Array),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Gateway => "Gateway",
            Self::Array => "Array",
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
pub(super) struct Current {
    pub device: String,
    pub part: Part,
    pub version: String,
}

#[derive(Default, PartialEq, Eq, Debug)]
pub(super) struct Versions {
    pub gateway: Option<String>,
    pub array: Option<String>,
    pub current: Vec<Current>,
}

impl Versions {
    fn target(&self, part: Part) -> Option<&str> {
        match part {
            Part::Gateway => self.gateway.as_deref(),
            Part::Array => self.array.as_deref(),
        }
    }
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
        if let Some((part, version)) = line
            .strip_prefix("bundle ")
            .and_then(|rest| rest.split_once(" = "))
        {
            match Part::parse(part) {
                Some(Part::Gateway) => versions.gateway = Some(version.to_string()),
                Some(Part::Array) => versions.array = Some(version.to_string()),
                None => {}
            }
        } else if let Some((device, rest)) = line.split_once(": ")
            && device.starts_with("unit ")
            && let Some((part, version)) = rest.split_once(" now = ")
            && let Some(part) = Part::parse(part)
        {
            versions.current.push(Current {
                device: device.to_string(),
                part,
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
    fn changes(&self, current: &Current) -> Option<&str> {
        let target = self.versions.target(current.part)?;
        (self.force
            || self
                .versions
                .current
                .iter()
                .any(|other| other.part == current.part && other.version != target))
        .then_some(target)
    }

    pub(super) fn ui(&self, ui: &egui::Ui) -> Answer {
        let mut answer = Answer::Pending;
        let modal =
            egui::Modal::new(egui::Id::unique("firmware-update-confirm")).show(ui.ctx(), |ui| {
                ui.set_width(460.0);
                ui.heading("Update the firmware?");
                ui.add_space(4.0);
                for part in [Part::Gateway, Part::Array] {
                    if let Some(target) = self.versions.target(part) {
                        ui.label(format!("bundle {}: v{target}", part.label()));
                    }
                }
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        egui::Grid::new("firmware-update-confirm-grid")
                            .num_columns(4)
                            .spacing([12.0, 4.0])
                            .striped(true)
                            .show(ui, |ui| {
                                for current in &self.versions.current {
                                    ui.label(&current.device);
                                    ui.label(current.part.label());
                                    ui.monospace(&current.version);
                                    match self.changes(current) {
                                        Some(target) => ui.monospace(format!("-> {target}")),
                                        None => ui.weak("(unchanged)"),
                                    };
                                    ui.end_row();
                                }
                            });
                    });
                if !self
                    .versions
                    .current
                    .iter()
                    .any(|current| self.changes(current).is_some())
                {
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

    fn current(device: &str, part: Part, version: &str) -> Current {
        Current {
            device: device.to_string(),
            part,
            version: version.to_string(),
        }
    }

    #[test]
    fn the_check_output_is_read_into_bundle_and_device_versions() {
        let versions = parse(&logs(&[
            "Loaded bundle: built_at=\"2026-12-07\"",
            "bundle Gateway = 0.2.0",
            "unit 0: Gateway now = 0.1.0",
            "unit 1: Gateway now = 0.2.0",
            "bundle Array = 0.3.0",
            "  [ArrayInit] attempt 1/6 failed: timeout",
            "unit 0 dev 0: Array now = 0.3.0",
            "unit 1 dev 19: Array now = 0.2.9",
            "[process finished]",
        ]));
        assert_eq!(
            versions,
            Versions {
                gateway: Some("0.2.0".to_string()),
                array: Some("0.3.0".to_string()),
                current: vec![
                    current("unit 0", Part::Gateway, "0.1.0"),
                    current("unit 1", Part::Gateway, "0.2.0"),
                    current("unit 0 dev 0", Part::Array, "0.3.0"),
                    current("unit 1 dev 19", Part::Array, "0.2.9"),
                ],
            }
        );
    }

    #[test]
    fn only_a_finished_check_that_reported_a_device_opens_the_dialog() {
        assert!(
            outcome(&logs(&[
                "bundle Array = 0.3.0",
                "unit 0 dev 0: Array now = 0.3.0",
                "[process finished]",
            ]))
            .is_ok()
        );
        assert!(
            outcome(&logs(&[
                "unit 0 dev 0: Array now = 0.3.0",
                "[process exited with code 1]",
            ]))
            .is_err()
        );
        assert!(outcome(&logs(&["bundle Array = 0.3.0", "[process finished]"])).is_err());
    }

    fn changes(confirm: &Confirm) -> Vec<Option<String>> {
        confirm
            .versions
            .current
            .iter()
            .map(|c| confirm.changes(c).map(str::to_string))
            .collect()
    }

    #[test]
    fn every_device_of_a_part_is_rewritten_once_one_of_them_differs() {
        let confirm = Confirm {
            versions: parse(&logs(&[
                "bundle Array = 0.3.0",
                "unit 0 dev 0: Array now = 0.3.0",
                "unit 0 dev 1: Array now = 0.2.0",
                "unit 0: Gateway now = 0.1.0",
            ])),
            force: false,
        };
        assert_eq!(
            changes(&confirm),
            [Some("0.3.0".to_string()), Some("0.3.0".to_string()), None]
        );
    }

    #[test]
    fn a_part_on_the_bundle_version_is_unchanged_unless_forced() {
        let mut confirm = Confirm {
            versions: parse(&logs(&[
                "bundle Array = 0.3.0",
                "bundle Gateway = 0.1.0",
                "unit 0 dev 0: Array now = 0.3.0",
                "unit 0 dev 1: Array now = 0.3.0",
                "unit 0: Gateway now = 0.0.9",
            ])),
            force: false,
        };
        assert_eq!(changes(&confirm), [None, None, Some("0.1.0".to_string())]);
        confirm.force = true;
        assert_eq!(
            changes(&confirm),
            [
                Some("0.3.0".to_string()),
                Some("0.3.0".to_string()),
                Some("0.1.0".to_string())
            ]
        );
    }

    #[test]
    fn the_dialog_waits_until_a_button_is_pressed() {
        let confirm = Confirm {
            versions: parse(&logs(&[
                "bundle Gateway = 0.2.0",
                "unit 0: Gateway now = 0.1.0",
            ])),
            force: false,
        };
        egui::__run_test_ui(|ui| assert_eq!(confirm.ui(ui), Answer::Pending));
    }
}
