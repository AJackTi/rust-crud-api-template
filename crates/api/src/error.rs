//! JSON error envelope and mapping from application errors to HTTP responses.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use crud_application::ApplicationError;
use serde::Serialize;
use utoipa::ToSchema;

/// Error payload returned by every failing endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ErrorResponse {
    /// Machine-readable error object.
    pub error: ErrorBody,
}

/// Fields of [`ErrorResponse`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct ErrorBody {
    /// Stable machine-readable code: `validation_error`, `not_found`,
    /// `service_unavailable` or `internal_error`.
    pub code: String,
    /// Human-readable message that is safe to show to API clients.
    pub message: String,
}

/// Transport-level error that renders as [`ErrorResponse`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl ApiError {
    /// Builds a `400 validation_error` response.
    #[must_use]
    pub fn validation(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            code: "validation_error",
            message: message.into(),
        }
    }

    /// Builds a `503 service_unavailable` response.
    #[must_use]
    pub fn service_unavailable(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "service_unavailable",
            message: message.into(),
        }
    }

    /// HTTP status attached to this error.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.status
    }

    /// Stable machine-readable error code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        self.code
    }

    /// Human-readable message returned to the client.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl From<ApplicationError> for ApiError {
    fn from(error: ApplicationError) -> Self {
        match error {
            ApplicationError::Validation(message) => Self::validation(message),
            ApplicationError::NotFound => Self {
                status: StatusCode::NOT_FOUND,
                code: "not_found",
                message: "task not found".to_owned(),
            },
            ApplicationError::Internal(detail) => {
                tracing::error!(error = %detail, "internal application error");
                Self {
                    status: StatusCode::INTERNAL_SERVER_ERROR,
                    code: "internal_error",
                    message: "internal server error".to_owned(),
                }
            }
            other => {
                tracing::error!(error = %other, "unexpected application error");
                Self {
                    status: StatusCode::INTERNAL_SERVER_ERROR,
                    code: "internal_error",
                    message: "internal server error".to_owned(),
                }
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorResponse {
            error: ErrorBody {
                code: self.code.to_owned(),
                message: self.message,
            },
        };
        (self.status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_errors_map_to_expected_status_and_code() {
        let validation: ApiError = ApplicationError::Validation("bad input".to_owned()).into();
        assert_eq!(validation.status(), StatusCode::BAD_REQUEST);
        assert_eq!(validation.code(), "validation_error");
        assert_eq!(validation.message(), "bad input");

        let not_found: ApiError = ApplicationError::NotFound.into();
        assert_eq!(not_found.status(), StatusCode::NOT_FOUND);
        assert_eq!(not_found.code(), "not_found");

        let internal: ApiError = ApplicationError::Internal("secret detail".to_owned()).into();
        assert_eq!(internal.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(internal.code(), "internal_error");
        assert_eq!(
            internal.message(),
            "internal server error",
            "internal details must never leak to clients"
        );
    }
}
