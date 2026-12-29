use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
pub enum AppError {
    Invalid(&'static str),
    Conflict(&'static str),
    Missing,
    Database(sqlx::Error),
}
impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        match e {
            sqlx::Error::RowNotFound => Self::Missing,
            other => Self::Database(other),
        }
    }
}
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            Self::Invalid(msg) => (StatusCode::BAD_REQUEST, msg),
            Self::Conflict(msg) => (StatusCode::CONFLICT, msg),
            Self::Missing => (StatusCode::NOT_FOUND, "Rekod tidak ditemui."),
            Self::Database(e) => {
                eprintln!("{e}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Ralat pangkalan data.")
            }
        }
        .into_response()
    }
}
