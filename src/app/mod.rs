//! The launcher: what the `sapien` binary runs, in a terminal natively and
//! in a page as wasm.

mod args;
#[cfg(not(target_arch = "wasm32"))]
mod files;
#[cfg(any(target_arch = "wasm32", test))]
mod fit;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod ssh;
#[cfg(test)]
mod tests;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use native::run;
#[cfg(target_arch = "wasm32")]
pub use web::run;
