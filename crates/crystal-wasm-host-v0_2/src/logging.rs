use crate::crystal;
use crystal_wasm_host_common::{logging::log_tracing, state::PluginHostState};

impl crystal::plugin::logging::Host for PluginHostState {
    fn log(
        &mut self,
        level: crystal::plugin::logging::Level,
        message: String,
    ) -> wasmtime::Result<()> {
        match level {
            crystal::plugin::logging::Level::Trace => tracing::trace!("[plugin] {message}"),
            crystal::plugin::logging::Level::Debug => tracing::debug!("[plugin] {message}"),
            crystal::plugin::logging::Level::Info => tracing::info!("[plugin] {message}"),
            crystal::plugin::logging::Level::Warn => tracing::warn!("[plugin] {message}"),
            crystal::plugin::logging::Level::Error => tracing::error!("[plugin] {message}"),
        }
        Ok(())
    }

    fn log_tracing(&mut self, event: Vec<u8>) -> wasmtime::Result<()> {
        log_tracing(&event);
        Ok(())
    }
}
