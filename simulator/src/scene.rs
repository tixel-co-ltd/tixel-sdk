use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use tixel_rs_firmware_emulator::{Chain, UdpEmulator, Unit};
use tokio::runtime::Runtime;

struct Running {
    chain: Arc<Mutex<Chain>>,
    num_units: usize,
    _runtime: Runtime,
}

impl Running {
    fn spawn(port: u16, num_units: usize) -> io::Result<(Self, u16)> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()?;
        let emulator = runtime.block_on(UdpEmulator::bind(num_units, port))?;
        let port = emulator.port()?;
        let chain = emulator.chain();
        runtime.spawn(async move {
            if let Err(e) = emulator.run().await {
                tracing::error!("the emulated Units stopped: {e}");
            }
        });
        Ok((
            Self {
                chain,
                num_units,
                _runtime: runtime,
            },
            port,
        ))
    }
}

pub(crate) struct Scene {
    port: u16,
    running: Option<Running>,
}

impl Scene {
    pub(crate) fn new(port: u16, num_units: usize) -> io::Result<Self> {
        let (running, port) = Running::spawn(port, num_units)?;
        Ok(Self {
            port,
            running: Some(running),
        })
    }

    pub(crate) fn port(&self) -> u16 {
        self.port
    }

    pub(crate) fn resize(&mut self, num_units: usize) -> io::Result<()> {
        let previous = match self.running.take() {
            Some(running) if running.num_units == num_units => {
                self.running = Some(running);
                return Ok(());
            }
            Some(running) => Some(running.num_units),
            None => None,
        };
        match Running::spawn(self.port, num_units) {
            Ok((rebuilt, _)) => {
                self.running = Some(rebuilt);
                Ok(())
            }
            Err(e) => {
                self.running = previous.and_then(|num_units| {
                    Running::spawn(self.port, num_units)
                        .ok()
                        .map(|(running, _)| running)
                });
                Err(e)
            }
        }
    }

    pub(crate) fn sample<R>(&self, f: impl FnOnce(&[Unit]) -> R) -> Option<R> {
        self.running.as_ref().map(|running| {
            f(running
                .chain
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .units())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_resize_to_the_same_number_of_units_keeps_the_emulator() {
        let mut scene = Scene::new(0, 2).unwrap();
        let chain = Arc::clone(&scene.running.as_ref().unwrap().chain);
        scene.resize(2).unwrap();
        assert!(Arc::ptr_eq(&scene.running.as_ref().unwrap().chain, &chain));
        assert_eq!(scene.sample(<[Unit]>::len), Some(2));
    }

    #[test]
    fn a_resize_to_another_number_of_units_rebuilds_the_emulator_on_the_same_port() {
        let mut scene = Scene::new(0, 1).unwrap();
        let port = scene.port();
        scene.resize(3).unwrap();
        assert_eq!(scene.sample(<[Unit]>::len), Some(3));
        scene.resize(1).unwrap();
        assert_eq!(scene.sample(<[Unit]>::len), Some(1));
        assert_eq!(scene.port(), port);
    }
}
