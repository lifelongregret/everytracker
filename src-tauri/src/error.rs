use std::error::Error as StdError;

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

/// The single error type crossing the IPC boundary.
///
/// Serialized to the frontend as `{ code, message, detail }`, so the UI can show
/// a friendly message while the log keeps the full chain.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("migration failed: {0}")]
    Migration(#[from] rusqlite_migration::Error),

    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),

    #[error("invalid input: {0}")]
    Validation(String),

    #[error("entry {0} was not found")]
    NotFound(i64),

    #[error("{0}")]
    Conflict(String),

    #[error(
        "this library was created by a newer version (schema {found}, this build supports {supported})"
    )]
    SchemaTooNew { found: i64, supported: i64 },

    #[error("{0}")]
    Internal(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Stable, machine-readable code. The frontend may branch on these.
    pub fn code(&self) -> &'static str {
        match self {
            Error::Database(_) => "database",
            Error::Migration(_) => "migration",
            Error::Io(_) => "io",
            Error::Validation(_) => "validation",
            Error::NotFound(_) => "not_found",
            Error::Conflict(_) => "conflict",
            Error::SchemaTooNew { .. } => "schema_too_new",
            Error::Internal(_) => "internal",
        }
    }

    /// The underlying cause chain, useful for the log and the support bundle.
    pub fn detail(&self) -> Option<String> {
        let mut parts = Vec::new();
        let mut source = StdError::source(self);
        while let Some(cause) = source {
            parts.push(cause.to_string());
            source = cause.source();
        }

        if parts.is_empty() {
            None
        } else {
            Some(parts.join(": "))
        }
    }
}

impl Serialize for Error {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 3)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.serialize_field("detail", &self.detail())?;
        state.end()
    }
}
