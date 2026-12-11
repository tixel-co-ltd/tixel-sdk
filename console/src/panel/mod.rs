mod firmware;
mod simulator;

pub(crate) use firmware::FirmwarePanel;
pub(crate) use simulator::SimulatorPanel;

use eframe::egui;

use crate::launch::tool_bin;
use crate::process::ManagedProcess;

fn spawn_tool(name: &str, args: &[String]) -> Result<ManagedProcess, String> {
    let bin = tool_bin(name).map_err(|e| format!("cannot resolve {name}: {e}"))?;
    ManagedProcess::spawn(&bin, args).map_err(|e| {
        let os = e
            .raw_os_error()
            .map_or_else(String::new, |code| format!(" (os error {code})"));
        format!("failed to start {}: {}{os}", bin.display(), e.kind())
    })
}

fn log_view<'a>(ui: &mut egui::Ui, lines: Option<impl Iterator<Item = &'a String>>) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .stick_to_bottom(true)
        .show(ui, |ui| match lines {
            Some(lines) => {
                for line in lines {
                    ui.monospace(line);
                }
            }
            None => {
                ui.weak("no output yet");
            }
        });
}
