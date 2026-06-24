use axum::{
    Json,
    http::StatusCode,
    extract::{Multipart, State},
    response::IntoResponse,
};

use chrono::Utc;
use serde_json::json;
use sqlx::PgPool;

const MAX_SIZE: usize = 5 * 1024 * 1024; // 5MB

pub async fn upload_file(
    State(pool): State<PgPool>,
    mut multipart: Multipart,
) -> impl IntoResponse {
    loop {
        let field = match multipart.next_field().await {
            Ok(Some(f)) => f,
            Ok(None) => break,
            Err(_) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Erro ao ler multipart" })),
                ).into_response()
            }
        };

        let file_name = field.file_name().unwrap_or("sem_arquivo").to_string();

        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(_) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "Erro ao ler arquivo" })),
                ).into_response()
            }
        };

        if bytes.len() > MAX_SIZE {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(json!({ "error": "Arquivo muito grande, máximo 5MB" })),
            ).into_response();
        }

        let id = nanoid::nanoid!(12);
        let r2_path = format!("images/{}/{}", id, file_name);
        let size = bytes.len() as i64;

        match sqlx::query(
            "INSERT INTO image_files (id, user_id, size, file_name, r2_path, created_at) VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind("user_id_placeholder")
        .bind(size)
        .bind(file_name)
        .bind(r2_path)
        .bind(Utc::now())
        .execute(&pool)
        .await
        {
            Ok(_) => {},
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": "Erro ao salvar no banco" })),
                ).into_response()
            }
        }
    }

    (
        StatusCode::CREATED,
        Json(json!({ "message": "Upload realizado com sucesso" })),
    ).into_response()
}
