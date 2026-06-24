mod routes;
mod models;

use axum::{
    Router, http::{Method, StatusCode, header}, routing::{get, post}
};

use tower_http::cors::{Any, CorsLayer};
use routes::upload::upload_file;
use routes::auth::auth_router;

use sqlx::{
    PgPool,
    postgres::PgConnectOptions,
};
use std::str::FromStr;

#[tokio::main]
async fn main() {
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Falha ao instalar crypto provider");

    dotenvy::dotenv().ok();

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");

    let options = PgConnectOptions::from_str(&database_url)
        .unwrap()
        .statement_cache_capacity(0);
    let pool = PgPool::connect_with(options).await.unwrap();

    let cors = CorsLayer::new()
        .allow_methods([Method::GET, Method::POST])
        .allow_origin(Any)
        .allow_headers([header::CONTENT_TYPE]);

    let app = Router::new()
        .route("/", get(health))
        .route("/upload", post(upload_file))
        .nest("/auth", auth_router())
        .with_state(pool)
        .layer(cors);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn health() -> StatusCode {
    StatusCode::OK
}