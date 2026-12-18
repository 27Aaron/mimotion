use std::{ffi::OsString, fmt};

const BIN_NAME: &str = env!("CARGO_PKG_NAME");
const VERSION: &str = env!("CARGO_PKG_VERSION");
const DESCRIPTION: &str = env!("CARGO_PKG_DESCRIPTION");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliAction {
    Run,
    Help,
    Version,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliError {
    argument: String,
}

impl CliError {
    fn unexpected(argument: impl Into<String>) -> Self {
        Self {
            argument: argument.into(),
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "error: unexpected argument '{}'\n\nUsage: {BIN_NAME} [OPTIONS]\n\nFor more information, try '--help'.",
            self.argument
        )
    }
}

impl std::error::Error for CliError {}

pub fn parse_args<I>(args: I) -> Result<CliAction, CliError>
where
    I: IntoIterator<Item = OsString>,
{
    let mut iter = args.into_iter();
    let Some(first) = iter.next() else {
        return Ok(CliAction::Run);
    };

    let action = match first.to_str() {
        Some("-h" | "--help") => CliAction::Help,
        Some("-V" | "--version") => CliAction::Version,
        _ => return Err(CliError::unexpected(first.to_string_lossy())),
    };

    if let Some(extra) = iter.next() {
        return Err(CliError::unexpected(extra.to_string_lossy()));
    }

    Ok(action)
}

pub fn version_text() -> String {
    format!("{BIN_NAME} {VERSION}")
}

pub fn help_text() -> String {
    format!(
        "\
{DESCRIPTION}

Usage: {BIN_NAME} [OPTIONS]

Options:
  -h, --help     Print help
  -V, --version  Print version

Environment Variables:
  DATABASE_URL             SQLite database path [default: ./data/mimotion.db]
  ENCRYPTION_KEY           64-char hex AES-256-GCM key (required)
  JWT_SECRET               JWT signing secret, >= 32 bytes (required)
  ADMIN_USERNAME           Initial admin username [default: admin]
  ADMIN_PASSWORD           Initial admin password [default: password]
  MIMOTION_HOST            Web server bind IP [default: 127.0.0.1]
  PORT                     Web server bind port [default: 3000]
  AUTH_COOKIE_SECURE       Set Secure cookie flag (true/false)
  WORKER_CONCURRENCY       Scheduler worker concurrency [default: 3]
  WORKER_POLL_INTERVAL_MS  Scheduler poll interval in ms [default: 10000]
  RUST_LOG                 Log filter directive [default: off,mimotion=info]
"
    )
}

#[cfg(test)]
mod tests;
