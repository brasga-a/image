use crate::models::user::{CreateUser, LoginUser, User};

use argon2::{Argon2, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json, Router,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    response::IntoResponse,
    routing::post,
};
use jsonwebtoken::{encode, EncodingKey, Header};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;

// --- Claims JWT ---

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: String,
    exp: usize,
}

fn generate_token(user_id: &str) -> Result<String, jsonwebtoken::errors::Error> {
    let claims = Claims {
        sub: user_id.to_string(),
        exp: (chrono::Utc::now() + chrono::Duration::days(7)).timestamp() as usize,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(
            std::env::var("JWT_SECRET")
                .expect("JWT_SECRET não definida")
                .as_bytes(),
        ),
    )
}

// --- Handlers ---

pub async fn create_user(
    State(pool): State<PgPool>,
    payload: Result<Json<CreateUser>, JsonRejection>,
) -> impl IntoResponse {
    let Json(payload) = match payload {
        Ok(p) => p,
        Err(_) => {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({ "error": "Campos obrigatórios: username, email, password" })),
            ).into_response()
        }
    };

    let salt = SaltString::generate(&mut OsRng);

    let password_hash = match Argon2::default().hash_password(payload.password.as_bytes(), &salt) {
        Ok(hash) => hash.to_string(),
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "Erro ao processar senha" })),
            ).into_response()
        }
    };

    match sqlx::query("INSERT INTO users (username, email, password_hash) VALUES ($1, $2, $3)")
    .bind(payload.username)
    .bind(payload.email)
    .bind(password_hash)
    .execute(&pool)
    .await
    {
        Ok(_) => (
            StatusCode::CREATED,
            Json(json!({ "message": "Usuário criado com sucesso" })),
        ).into_response(),
        Err(sqlx::Error::Database(e)) if e.constraint() == Some("users_email_key") => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "Email já cadastrado" })),
        ).into_response(),
        Err(sqlx::Error::Database(e)) if e.constraint() == Some("users_username_key") => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "Username já cadastrado" })),
        ).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "Erro interno" })),
        ).into_response(),
    }
}

pub async fn login_user(
    State(pool): State<PgPool>,
    payload: Result<Json<LoginUser>, JsonRejection>,
) -> impl IntoResponse {
    let Json(payload) = match payload {
        Ok(p) => p,
        Err(_) => {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({ "error": "Campos obrigatórios: identifier, password" })),
            ).into_response()
        }
    };

    // println!("{}", payload.identifier);

    let user = match sqlx::query_as::<_, User>(
        "SELECT id, username, email, password_hash, account_status, created_at, updated_at FROM users WHERE username = $1 OR email = $1",
    )
    .bind(&payload.identifier)
    .fetch_one(&pool)
    .await
    {
        Ok(user) => user,
        Err(e) => {
            // println!("Erro ao buscar usuário no banco {}", e);
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "Credenciais inválidas" })),
            ).into_response()
        }
    };

    match user.account_status.as_str() {
        "suspended" => {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Conta suspensa" })),
            ).into_response()
        }
        "banned" => {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "Conta banida permanentemente" })),
            ).into_response()
        }
        _ => {}
    }

    let parsed_hash = match argon2::PasswordHash::new(&user.password_hash) {
        Ok(hash) => hash,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "Erro interno" })),
            ).into_response()
        }
    };

    if Argon2::default()
        .verify_password(payload.password.as_bytes(), &parsed_hash)
        .is_err()
    {
        println!("Senha incorreta para o usuário: {}", user.username);
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "Credenciais inválidas" })),
        ).into_response();
    }

    let token = match generate_token(&user.id.to_string()) {
        Ok(t) => t,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "Erro ao gerar token" })),
            ).into_response()
        }
    };

    (
        StatusCode::OK,
        Json(json!({
            "message": "Login bem-sucedido",
            "token": token
        })),
    ).into_response()
}

// --- Router ---

pub fn auth_router() -> Router<PgPool> {
    Router::new()
        .route("/register", post(create_user))
        .route("/login", post(login_user))
}
