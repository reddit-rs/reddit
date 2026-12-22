//! Prints the library's log records to stderr.

use log::{Level, LevelFilter, Log, Metadata, Record};

struct StderrLogger;

impl Log for StderrLogger {
    /// Dependencies log connection details that do not concern CLI users.
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target().split("::").next() == Some(env!("CARGO_CRATE_NAME"))
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        match record.level() {
            Level::Error => eprintln!("error: {}", record.args()),
            Level::Warn => eprintln!("warning: {}", record.args()),
            Level::Info | Level::Debug | Level::Trace => eprintln!("{}", record.args()),
        }
    }

    fn flush(&self) {}
}

pub fn init() {
    log::set_logger(&StderrLogger).expect("the logger is only installed once");
    log::set_max_level(LevelFilter::Info);
}
