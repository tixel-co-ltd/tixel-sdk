use std::time::Duration;

use eframe::egui;

use crate::panel::{FirmwarePanel, SimulatorPanel};
use crate::update::Updater;

const SIMULATOR_KEY: &str = "simulator";
const FIRMWARE_KEY: &str = "firmware";
const UPDATE_KEY: &str = "update";

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tab {
    #[default]
    Simulator,
    Firmware,
    About,
}

#[derive(Default)]
pub(crate) struct ConsoleApp {
    tab: Tab,
    simulator: SimulatorPanel,
    firmware: FirmwarePanel,
    updater: Updater,
}

impl ConsoleApp {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = Self::default();
        if let Some(storage) = cc.storage {
            if let Some(config) = eframe::get_value(storage, SIMULATOR_KEY) {
                app.simulator.config = config;
            }
            if let Some(config) = eframe::get_value(storage, FIRMWARE_KEY) {
                app.firmware.config = config;
            }
            if let Some(config) = eframe::get_value(storage, UPDATE_KEY) {
                app.updater.config = config;
            }
        }
        if app.updater.config.auto_check {
            app.updater.check();
        }
        app
    }
}

impl eframe::App for ConsoleApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.simulator.pump();
        self.firmware.pump();
        self.updater.pump();
        if self.simulator.is_running() || self.firmware.is_running() || self.updater.is_busy() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Simulator, "Simulator");
                ui.selectable_value(&mut self.tab, Tab::Firmware, "Firmware");
                ui.selectable_value(&mut self.tab, Tab::About, "About");
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            self.updater.banner(ui);
            match self.tab {
                Tab::Simulator => self.simulator.ui(ui),
                Tab::Firmware => self.firmware.ui(ui),
                Tab::About => crate::panel::about::ui(ui, &mut self.updater),
            }
        });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, SIMULATOR_KEY, &self.simulator.config);
        eframe::set_value(storage, FIRMWARE_KEY, &self.firmware.config);
        eframe::set_value(storage, UPDATE_KEY, &self.updater.config);
    }
}
