//! Node-API conversions only; no duplicate provider implementations.
use channelkit_binding_core::{NativeAdapter as Adapter, envelope, error_value};
use napi::{Error, Result, bindgen_prelude::Buffer};
use napi_derive::napi;

#[napi]
pub struct NativeAdapter {
    inner: Adapter,
}
#[napi]
impl NativeAdapter {
    #[napi(constructor)]
    pub fn new(config: String) -> Result<Self> {
        Adapter::new(&config)
            .map(|inner| Self { inner })
            .map_err(|error| Error::from_reason(error_value(&error).to_string()))
    }
    #[napi]
    pub fn metadata(&self) -> String {
        envelope(Ok(self.inner.metadata()))
    }
    #[napi]
    pub fn receive(&self, body: Buffer, metadata: String) -> String {
        envelope(self.inner.receive(&body, &metadata))
    }
    #[napi]
    pub async fn call(&self, operation: String) -> String {
        envelope(self.inner.call(&operation).await)
    }
}
#[napi]
pub fn utility(name: String, input: String) -> String {
    envelope(channelkit_binding_core::utility(&name, &input))
}
#[napi]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
