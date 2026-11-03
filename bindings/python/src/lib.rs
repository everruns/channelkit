//! Python conversions only. Provider behavior lives in Channelkit's Rust adapters.
use channelkit_binding_core::{NativeAdapter as Adapter, envelope, error_value};
use pyo3::{exceptions::PyValueError, prelude::*};

#[pyclass(module = "channelkit._native")]
struct NativeAdapter {
    inner: Adapter,
}
#[pymethods]
impl NativeAdapter {
    #[new]
    fn new(config: &str) -> PyResult<Self> {
        Adapter::new(config)
            .map(|inner| Self { inner })
            .map_err(|error| PyValueError::new_err(error_value(&error).to_string()))
    }
    fn metadata(&self) -> String {
        envelope(Ok(self.inner.metadata()))
    }
    fn receive(&self, body: &[u8], metadata: &str) -> String {
        envelope(self.inner.receive(body, metadata))
    }
    fn call<'py>(&self, py: Python<'py>, operation: String) -> PyResult<Bound<'py, PyAny>> {
        let adapter = self.inner.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            Ok(envelope(adapter.call(&operation).await))
        })
    }
}
#[pyfunction]
fn utility(name: &str, input: &str) -> String {
    envelope(channelkit_binding_core::utility(name, input))
}
#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<NativeAdapter>()?;
    module.add_function(wrap_pyfunction!(utility, module)?)?;
    module.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
