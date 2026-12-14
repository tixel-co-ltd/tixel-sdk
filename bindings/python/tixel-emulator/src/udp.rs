use std::sync::mpsc;
use std::thread::JoinHandle;

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use tixel_rs_firmware_emulator::UdpEmulator as CoreUdpEmulator;
use tokio::sync::oneshot;

use crate::current_thread;

struct Serving {
    shutdown: oneshot::Sender<()>,
    thread: JoinHandle<()>,
}

#[pyclass(name = "UdpEmulator", module = "tixel_emulator")]
pub struct UdpEmulator {
    port: u16,
    serving: Option<Serving>,
}

impl UdpEmulator {
    fn stop(&mut self) {
        if let Some(serving) = self.serving.take() {
            let _ = serving.shutdown.send(());
            let _ = serving.thread.join();
        }
    }
}

impl Drop for UdpEmulator {
    fn drop(&mut self) {
        self.stop();
    }
}

#[pymethods]
impl UdpEmulator {
    #[new]
    #[pyo3(signature = (units, port = 0))]
    fn new(py: Python<'_>, units: usize, port: u16) -> PyResult<Self> {
        let runtime = current_thread()?;
        let (bound_tx, bound_rx) = mpsc::channel();
        let (shutdown, shutdown_rx) = oneshot::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("tixel-udp-emulator".to_owned())
            .spawn(move || {
                runtime.block_on(async move {
                    let emulator = match CoreUdpEmulator::bind(units, port).await {
                        Ok(emulator) => emulator,
                        Err(e) => {
                            let _ = bound_tx.send(Err(e));
                            return;
                        }
                    };
                    let _ = bound_tx.send(emulator.port());
                    tokio::select! {
                        _ = emulator.run() => {}
                        _ = shutdown_rx => {}
                    }
                });
            })
            .map_err(|e| PyRuntimeError::new_err(e.to_string()))?;
        let port = py
            .detach(move || bound_rx.recv())
            .map_err(|_| PyRuntimeError::new_err("the UDP emulator thread exited"))?
            .map_err(|e| {
                PyRuntimeError::new_err(format!("failed to bind the UDP emulator: {e}"))
            })?;
        Ok(Self {
            port,
            serving: Some(Serving { shutdown, thread }),
        })
    }

    #[getter]
    fn port(&self) -> u16 {
        self.port
    }

    #[getter]
    fn interface(&self) -> String {
        format!("loopback:{}", self.port)
    }

    fn close(&mut self, py: Python<'_>) {
        py.detach(|| self.stop());
    }

    fn __enter__(slf: Bound<'_, Self>) -> Bound<'_, Self> {
        slf
    }

    #[pyo3(signature = (_exc_type = None, _exc_value = None, _traceback = None))]
    fn __exit__(
        &mut self,
        py: Python<'_>,
        _exc_type: Option<Bound<'_, PyAny>>,
        _exc_value: Option<Bound<'_, PyAny>>,
        _traceback: Option<Bound<'_, PyAny>>,
    ) {
        self.close(py);
    }
}
