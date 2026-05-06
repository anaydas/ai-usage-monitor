mod handlers;
mod models;
mod pricing;

use axum::{
    routing::{get, post},
    Router,
};
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use tower_http::{
    cors::{Any, CorsLayer},
    services::ServeDir,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ai_usage_monitor=debug,tower_http=debug,axum::rejection=trace".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Database connection using DATABASE_URL env var
    // Defaulting to what's inside .env if not found in environment
    let _ = dotenvy::dotenv(); // Load .env file if available
    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://ai_monitor:password@localhost:5432/ai_monitor".to_string());

    tracing::info!("Connecting to database: {}", database_url);

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await;

    let pool = match pool {
        Ok(p) => {
            tracing::info!("Database connected successfully.");
            // Run migrations automatically
            tracing::info!("Running database migrations...");
            if let Err(e) = sqlx::migrate!("./migrations").run(&p).await {
                tracing::error!("Failed to run migrations: {}", e);
                // We'll not panic here just in case schema already exists 
                // and user wants to continue without migrating.
            }
            p
        }
        Err(e) => {
            tracing::error!("Failed to connect to database: {}. Exiting.", e);
            std::process::exit(1);
        }
    };

    let app_state = Arc::new(handlers::AppState { db: pool });

    // Enable CORS
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    // Build Axum router
    let app = Router::new()
        .route("/v1/traces", post(handlers::ingest_traces))
        .route("/api/metrics", get(handlers::get_metrics))
        .fallback_service(ServeDir::new("public"))
        .layer(cors)
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .with_state(app_state);

    let addr = tokio::net::TcpListener::bind("0.0.0.0:8080").await?;
    tracing::info!("Server listening on http://0.0.0.0:8080");

    axum::serve(addr, app).await?;

    Ok(())
}
