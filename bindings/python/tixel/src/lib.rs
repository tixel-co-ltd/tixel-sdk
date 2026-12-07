use pyo3::prelude::*;

mod client;
mod commands;
mod datagram;
mod future;
mod logging;
mod ops;
mod runtime;
mod stm;
mod udp;

#[pymodule(gil_used = false)]
fn _tixel(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(runtime::_shutdown_runtime, m)?)?;
    m.py()
        .import("atexit")?
        .call_method1("register", (m.getattr("_shutdown_runtime")?,))?;
    m.add("DEFAULT_MAX_INFLIGHT", tixel_rs::udp::DEFAULT_MAX_INFLIGHT)?;
    m.add(
        "ULTRASOUND_PERIOD",
        tixel_python_capsule::extract::duration_to_py(m.py(), tixel_rs::common::ULTRASOUND_PERIOD)?,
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
    m.add_class::<client::Client>()?;
    m.add_class::<client::FirmwareVersion>()?;
    m.add_class::<client::FirmwareConfig>()?;
    m.add_class::<udp::Interface>()?;
    m.add_class::<udp::TransportOption>()?;
    m.add_class::<datagram::Each>()?;
    m.add_function(wrap_pyfunction!(datagram::each, m)?)?;
    m.add_class::<datagram::Frames>()?;
    m.add_class::<datagram::Frame>()?;
    m.add_class::<datagram::Pattern>()?;
    m.add_class::<datagram::Modulation>()?;
    ops::register(m)?;
    stm::register(m)?;
    logging::register(m)?;
    commands::register(m)?;
    Ok(())
}
