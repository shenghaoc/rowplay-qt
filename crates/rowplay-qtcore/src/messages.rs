// SPDX-License-Identifier: GPL-3.0-or-later
//! The messages of Qt and QML, from `qInstallMessageHandler`.

#[cxx::bridge(namespace = "rowplay")]
mod ffi {
    extern "Rust" {
        fn log_debug(line: &str);
        fn log_info(line: &str);
        fn log_warning(line: &str);
        fn log_error(line: &str);
    }

    unsafe extern "C++" {
        include!("rowplay-qtcore/src/messages.h");

        fn install_message_handler();
        fn restore_message_handler();
    }
}

// Qt can call these functions on each of its threads. They call no Qt
// function, thus the handler cannot call itself.

fn log_debug(line: &str) {
    tracing::debug!(target: QtMessages::TARGET, "{line}");
}

fn log_info(line: &str) {
    tracing::info!(target: QtMessages::TARGET, "{line}");
}

fn log_warning(line: &str) {
    tracing::warn!(target: QtMessages::TARGET, "{line}");
}

fn log_error(line: &str) {
    tracing::error!(target: QtMessages::TARGET, "{line}");
}

/// While this value lives, each message of Qt and QML is also a `tracing`
/// event `<category>: <message>` with the target [`QtMessages::TARGET`]. Qt
/// continues to write the message to its default destination: stderr, or the
/// debugger on Windows.
#[derive(Debug)]
pub struct QtMessages(());

impl QtMessages {
    /// The target of the events.
    pub const TARGET: &str = "qt";

    /// Installs the message handler. Make one value only.
    #[must_use]
    pub fn install() -> Self {
        ffi::install_message_handler();
        QtMessages(())
    }
}

impl Drop for QtMessages {
    /// Qt can write a message after the end of `main`, when the state of
    /// `tracing` is gone.
    fn drop(&mut self) {
        ffi::restore_message_handler();
    }
}
