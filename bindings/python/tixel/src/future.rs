use std::future::Future;

use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::PyNone;

use crate::runtime;

pub(crate) struct Completed;

impl<'py> IntoPyObject<'py> for Completed {
    type Target = PyNone;
    type Output = Borrowed<'py, 'py, PyNone>;
    type Error = std::convert::Infallible;

    fn into_pyobject(self, py: Python<'py>) -> Result<Self::Output, Self::Error> {
        Ok(PyNone::get(py))
    }
}

#[pyclass]
struct CheckedCompletor;

#[pymethods]
impl CheckedCompletor {
    #[allow(clippy::unused_self)]
    fn __call__(
        &self,
        future: &Bound<'_, PyAny>,
        complete: &Bound<'_, PyAny>,
        value: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        if future.call_method0("cancelled")?.is_truthy()? {
            return Ok(());
        }
        complete.call1((value,))?;
        Ok(())
    }
}

#[pyclass]
struct AbortOnCancel(tokio::task::AbortHandle);

#[pymethods]
impl AbortOnCancel {
    fn __call__(&self, future: &Bound<'_, PyAny>) -> PyResult<()> {
        if future.call_method0("cancelled")?.is_truthy()? {
            self.0.abort();
        }
        Ok(())
    }
}

pub(crate) struct Completer {
    event_loop: Py<PyAny>,
    future: Py<PyAny>,
    completions: runtime::Completions,
}

impl Completer {
    pub(crate) fn new<'py>(
        py: Python<'py>,
        event_loop: &Bound<'py, PyAny>,
    ) -> PyResult<(Bound<'py, PyAny>, Self)> {
        let future = event_loop.call_method0("create_future")?;
        let completer = Self {
            event_loop: event_loop.clone().unbind(),
            future: future.clone().unbind(),
            completions: runtime::completions(py)?,
        };
        Ok((future, completer))
    }

    pub(crate) fn complete<T>(self, result: Result<T, tixel_rs::Error>)
    where
        T: for<'p> IntoPyObject<'p> + Send + 'static,
    {
        let Self {
            event_loop,
            future,
            completions,
        } = self;
        completions.post(move || {
            Python::attach(|py| {
                let result = result
                    .map_err(tixel_python_capsule::error::client)
                    .and_then(|val| val.into_py_any(py));
                let _ = set_result(event_loop.bind(py), future.bind(py), result);
            });
        });
    }
}

fn set_result(
    event_loop: &Bound<'_, PyAny>,
    future: &Bound<'_, PyAny>,
    result: PyResult<Py<PyAny>>,
) -> PyResult<()> {
    let py = event_loop.py();
    let (complete, val) = match result {
        Ok(val) => (future.getattr("set_result")?, val),
        Err(err) => (future.getattr("set_exception")?, err.into_py_any(py)?),
    };
    event_loop.call_method1(
        "call_soon_threadsafe",
        (CheckedCompletor, future, complete, val),
    )?;
    Ok(())
}

pub(crate) fn running_loop(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    py.import("asyncio")?.call_method0("get_running_loop")
}

pub(crate) fn abort_on_cancel(
    future: &Bound<'_, PyAny>,
    task: tokio::task::AbortHandle,
) -> PyResult<()> {
    future.call_method1("add_done_callback", (AbortOnCancel(task),))?;
    Ok(())
}

pub(crate) fn future_into_py<'py, F, T>(py: Python<'py>, fut: F) -> PyResult<Bound<'py, PyAny>>
where
    F: Future<Output = Result<T, tixel_rs::Error>> + Send + 'static,
    T: for<'p> IntoPyObject<'p> + Send + 'static,
{
    let (py_fut, completer) = Completer::new(py, &running_loop(py)?)?;
    let task = runtime::spawn(py, async move { completer.complete(fut.await) })?;
    abort_on_cancel(&py_fut, task)?;
    Ok(py_fut)
}
