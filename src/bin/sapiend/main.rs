//! The server: games by code and with strangers, for people who come over SSH.

#[cfg(unix)]
mod server;

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    server::run()
}

/// There is no server without a Unix, such as in a page. This lets everything be built
/// for one all the same.
#[cfg(not(unix))]
fn main() {}
