#![warn(clippy::all, clippy::pedantic)]

use anyhow::Result;
use axum::{Router, extract::Path, routing::get};

#[tokio::main]
async fn main() -> Result<()> {
    let app = Router::new().route("/{username}", get(greet));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();

    Ok(())
}

async fn greet(Path(username): Path<String>) -> String {
    format!("Hello, {username}!")
}
