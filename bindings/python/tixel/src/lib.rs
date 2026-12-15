use pyo3::prelude::*;

mod client;
mod commands;
mod datagram;
mod future;
mod logging;
mod ops;
mod push_command;
mod requests;
mod runtime;
mod stm;
mod udp;
mod value;

#[pymodule(gil_used = false)]
fn _tixel(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(runtime::_shutdown_runtime, m)?)?;
    m.py()
        .import("atexit")?
        .call_method1("register", (m.getattr("_shutdown_runtime")?,))?;
    m.add(
        "ULTRASOUND_PERIOD",
        tixel_python_capsule::convert::duration_to_py(m.py(), tixel_rs::common::ULTRASOUND_PERIOD)?,
    )?;
    m.add("ULTRASOUND_FREQ_HZ", tixel_rs::params::ULTRASOUND_FREQ_HZ)?;
    m.add("MOD_BUFFER_SAMPLES", tixel_rs::params::MOD_BUFFER_SAMPLES)?;
    m.add("BUFFER_SIZE_MIN", tixel_rs::params::BUFFER_SIZE_MIN)?;
    m.add(
        "EMISSION_MAX_INDICES",
        tixel_rs::params::EMISSION_MAX_INDICES,
    )?;
    m.add("NUM_FOCI_MAX", tixel_rs::params::NUM_FOCI_MAX)?;
    m.add("PWE_TABLE_SIZE", tixel_rs::commands::PWE_TABLE_SIZE)?;
    m.add("PULSE_WIDTH_PERIOD", tixel_rs::value::PULSE_WIDTH_PERIOD)?;
    m.add("PORT", tixel_rs::protocol::TIXEL_UDP_PORT)?;
    client::register(m)?;
    udp::register(m)?;
    push_command::register(m)?;
    datagram::register(m)?;
    value::register(m)?;
    ops::register(m)?;
    stm::register(m)?;
    logging::register(m)?;
    commands::register(m)?;
    requests::register(m)?;
    Ok(())
}
