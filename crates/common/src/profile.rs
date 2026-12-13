#![cfg_attr(not(feature = "tracy"), allow(clippy::missing_const_for_fn))]

pub use profiling;

/// Opens a Tracy CPU zone for the enclosing lexical scope.
///
/// Compiles to a no-op when the `tracy` feature is disabled.
#[cfg(feature = "tracy")]
#[macro_export]
macro_rules! profile_scope {
    ($name:expr) => {
        $crate::profile::profiling::scope!($name);
    };
    ($name:expr, $data:expr) => {
        $crate::profile::profiling::scope!($name, $data);
    };
}

/// Opens a Tracy CPU zone for the enclosing lexical scope.
///
/// Compiles to a no-op when the `tracy` feature is disabled.
#[cfg(not(feature = "tracy"))]
#[macro_export]
macro_rules! profile_scope {
    ($name:expr) => {};
    ($name:expr, $data:expr) => {
        let _ = &$data;
    };
}

/// Records a numeric value on a named Tracy plot.
///
/// Compiles to a no-op when the `tracy` feature is disabled.
#[cfg(feature = "tracy")]
#[macro_export]
macro_rules! profile_plot {
    ($name:literal, $value:expr) => {
        $crate::profile::profiling::tracy_client::plot!($name, $value);
    };
}

/// Records a numeric value on a named Tracy plot.
///
/// Compiles to a no-op when the `tracy` feature is disabled.
#[cfg(not(feature = "tracy"))]
#[macro_export]
macro_rules! profile_plot {
    ($name:literal, $value:expr) => {
        let _ = &$value;
    };
}

/// Returns whether this build includes Tracy profiler instrumentation.
#[must_use]
pub const fn enabled() -> bool {
    cfg!(feature = "tracy")
}

/// Starts the Tracy client if compiled with the `tracy` feature.
pub fn start() {
    #[cfg(feature = "tracy")]
    {
        let _ = profiling::tracy_client::Client::start();
    }
}

/// Marks the end of a rendered frame in Tracy.
pub fn frame_mark() {
    #[cfg(feature = "tracy")]
    {
        profiling::finish_frame!();
    }
}

/// Names the current thread in Tracy.
pub fn register_thread(name: &str) {
    #[cfg(feature = "tracy")]
    {
        profiling::register_thread!(name);
    }
    #[cfg(not(feature = "tracy"))]
    {
        let _ = name;
    }
}

/// Emits a timestamped message to the Tracy timeline.
pub fn message(text: &str) {
    #[cfg(feature = "tracy")]
    {
        if let Some(client) = profiling::tracy_client::Client::running() {
            client.message(text, 0);
        }
    }
    #[cfg(not(feature = "tracy"))]
    {
        let _ = text;
    }
}

/// Records a value on a dynamically named Tracy plot (capped to bound interned names).
pub fn plot_dynamic(name: &str, value: f64) {
    #[cfg(feature = "tracy")]
    {
        use std::collections::HashMap;
        use std::sync::{Mutex, OnceLock};

        const MAX_DYNAMIC_PLOTS: usize = 256;
        static NAMES: OnceLock<Mutex<HashMap<String, profiling::tracy_client::PlotName>>> =
            OnceLock::new();

        let Some(client) = profiling::tracy_client::Client::running() else {
            return;
        };
        let cache = NAMES.get_or_init(|| Mutex::new(HashMap::new()));
        let Ok(mut map) = cache.lock() else {
            return;
        };
        let plot_name = if let Some(&existing) = map.get(name) {
            existing
        } else if map.len() < MAX_DYNAMIC_PLOTS {
            let plot_name = profiling::tracy_client::PlotName::new_leak(name.to_owned());
            map.insert(name.to_owned(), plot_name);
            plot_name
        } else {
            return;
        };
        drop(map);
        client.plot(plot_name, value);
    }
    #[cfg(not(feature = "tracy"))]
    {
        let _ = (name, value);
    }
}

/// An RAII Tracy zone created from a runtime string (such as a JS game zone).
pub struct DynamicSpan {
    #[cfg(feature = "tracy")]
    _span: Option<profiling::tracy_client::Span>,
}

/// Starts a dynamically named Tracy zone that ends when the returned guard drops.
#[must_use]
pub fn span_dynamic(name: &str) -> DynamicSpan {
    #[cfg(feature = "tracy")]
    {
        let span = profiling::tracy_client::Client::running()
            .map(|client| client.span_alloc(Some(name), "js", "game.js", 0, 0));
        DynamicSpan { _span: span }
    }
    #[cfg(not(feature = "tracy"))]
    {
        let _ = name;
        DynamicSpan {}
    }
}
