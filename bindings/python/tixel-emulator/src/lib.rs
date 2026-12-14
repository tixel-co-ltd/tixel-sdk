use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

mod record;
mod udp;

fn current_thread() -> PyResult<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| PyRuntimeError::new_err(e.to_string()))
}

#[pymodule(gil_used = false)]
fn tixel_emulator(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<record::Emulator>()?;
    m.add_class::<record::Recorder>()?;
    m.add_class::<record::Record>()?;
    m.add_class::<record::Rms>()?;
    m.add_class::<record::Instant>()?;
    m.add_class::<record::RmsRecordOption>()?;
    m.add_class::<record::InstantRecordOption>()?;
    m.add_class::<record::Grid>()?;
    m.add_class::<udp::UdpEmulator>()?;
    Ok(())
}
