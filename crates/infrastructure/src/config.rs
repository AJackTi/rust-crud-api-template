//! Environment configuration.

use std::fmt;

use thiserror::Error;

/// Default listen host when `HOST` is not set.
pub const DEFAULT_HOST: &str = "127.0.0.1";
/// Default listen port when `PORT` is not set.
pub const DEFAULT_PORT: u16 = 3000;
/// Default SQLite URL when `DATABASE_URL` is not set.
pub const DEFAULT_DATABASE_URL: &str = "sqlite://tasks.db?mode=rwc";

/// Runtime configuration loaded from environment variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    /// Interface to bind (`HOST`, default `127.0.0.1`).
    pub host: String,
    /// Port to bind (`PORT`, default `3000`).
    pub port: u16,
    /// `SQLx` `SQLite` URL (`DATABASE_URL`, default `sqlite://tasks.db?mode=rwc`).
    pub database_url: String,
}

/// Errors returned while loading [`AppConfig`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// `PORT` was not an integer between 1 and 65535.
    #[error("PORT must be an integer between 1 and 65535 (got {0:?})")]
    InvalidPort(String),
    /// `DATABASE_URL` was set to an empty string.
    #[error("DATABASE_URL must not be empty")]
    EmptyDatabaseUrl,
}

impl AppConfig {
    /// Loads configuration from the process environment.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when `PORT` or `DATABASE_URL` is invalid.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Loads configuration from a key lookup; useful for tests and custom sources.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when `PORT` or `DATABASE_URL` is invalid.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let host = lookup("HOST")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| DEFAULT_HOST.to_owned());

        let port = match lookup("PORT") {
            Some(raw) => raw
                .trim()
                .parse::<u16>()
                .ok()
                .filter(|port| *port > 0)
                .ok_or(ConfigError::InvalidPort(raw))?,
            None => DEFAULT_PORT,
        };

        let database_url = match lookup("DATABASE_URL") {
            Some(raw) => {
                let trimmed = raw.trim().to_owned();
                if trimmed.is_empty() {
                    return Err(ConfigError::EmptyDatabaseUrl);
                }
                trimmed
            }
            None => DEFAULT_DATABASE_URL.to_owned(),
        };

        Ok(Self {
            host,
            port,
            database_url,
        })
    }

    /// Returns the `host:port` string passed to the TCP listener.
    #[must_use]
    pub fn bind_address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

impl fmt::Display for AppConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "host={}, port={}, database_url={}",
            self.host, self.port, self.database_url
        )
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    fn lookup(values: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = values
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        move |key: &str| map.get(key).cloned()
    }

    #[test]
    fn defaults_are_used_when_env_is_empty() {
        let config = AppConfig::from_lookup(lookup(&[])).expect("defaults are valid");
        assert_eq!(config.host, DEFAULT_HOST);
        assert_eq!(config.port, DEFAULT_PORT);
        assert_eq!(config.database_url, DEFAULT_DATABASE_URL);
        assert_eq!(config.bind_address(), "127.0.0.1:3000");
    }

    #[test]
    fn explicit_values_override_defaults() {
        let config = AppConfig::from_lookup(lookup(&[
            ("HOST", " 0.0.0.0 "),
            ("PORT", " 8080 "),
            ("DATABASE_URL", " sqlite::memory: "),
        ]))
        .expect("values are valid");
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.port, 8080);
        assert_eq!(config.database_url, "sqlite::memory:");
        assert_eq!(config.bind_address(), "0.0.0.0:8080");
    }

    #[test]
    fn invalid_ports_are_rejected() {
        for raw in ["", "0", "65536", "abc", "-1"] {
            let result = AppConfig::from_lookup(lookup(&[("PORT", raw)]));
            assert!(
                matches!(result, Err(ConfigError::InvalidPort(_))),
                "port {raw:?} must be rejected"
            );
        }
    }

    #[test]
    fn empty_database_url_is_rejected() {
        let result = AppConfig::from_lookup(lookup(&[("DATABASE_URL", "   ")]));
        assert_eq!(result, Err(ConfigError::EmptyDatabaseUrl));
    }
}
