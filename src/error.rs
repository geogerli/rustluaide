use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

/// Uniform API error that renders as `{"error": "..."}` with a proper status.
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(value: anyhow::Error) -> Self {
        Self::internal(format!("{value:#}"))
    }
}

impl From<std::io::Error> for ApiError {
    fn from(value: std::io::Error) -> Self {
        let status = match value.kind() {
            std::io::ErrorKind::NotFound => StatusCode::NOT_FOUND,
            std::io::ErrorKind::PermissionDenied => StatusCode::FORBIDDEN,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        Self::new(status, value.to_string())
    }
}

impl From<serde_json::Error> for ApiError {
    fn from(value: serde_json::Error) -> Self {
        Self::bad_request(format!("invalid JSON payload: {value}"))
    }
}

impl From<redb::Error> for ApiError {
    fn from(value: redb::Error) -> Self {
        Self::internal(format!("storage error: {value}"))
    }
}

impl From<redb::DatabaseError> for ApiError {
    fn from(value: redb::DatabaseError) -> Self {
        Self::internal(format!("storage error: {value}"))
    }
}

impl From<redb::TransactionError> for ApiError {
    fn from(value: redb::TransactionError) -> Self {
        Self::internal(format!("storage error: {value}"))
    }
}

impl From<redb::TableError> for ApiError {
    fn from(value: redb::TableError) -> Self {
        Self::internal(format!("storage error: {value}"))
    }
}

impl From<redb::StorageError> for ApiError {
    fn from(value: redb::StorageError) -> Self {
        Self::internal(format!("storage error: {value}"))
    }
}

impl From<redb::CommitError> for ApiError {
    fn from(value: redb::CommitError) -> Self {
        Self::internal(format!("storage error: {value}"))
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
