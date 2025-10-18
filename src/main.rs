#![warn(clippy::all, clippy::pedantic)]

use anyhow::Result;
use askama::Template;
use axum::{
    Router,
    extract::Path,
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use chrono::{DateTime, Utc};
use qrcode::render::svg;
use resvg::tiny_skia;
use serde::Deserialize;
use std::sync::Arc;
use usvg::{Options, Tree, fontdb};

thread_local! {
    static FONT_DB: Arc<fontdb::Database> = {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(db)
    }
}

#[derive(Debug, Deserialize)]
struct FirstCommit {
    first_commit: Option<FirstCommitInfo>,
}

#[derive(Debug, Deserialize)]
struct FirstCommitInfo {
    ts: i64,
    sha: Option<String>,
}

#[derive(Debug, Clone, Template)]
#[template(path = "sticker.svg")]
struct Sticker<'a> {
    username: &'a str,
    qrcode: &'a str,
    first_commit_date: &'a str,
    first_commit_sha: &'a str,
}

#[tokio::main]
async fn main() -> Result<()> {
    let app = Router::new().route("/{username}", get(generate_sticker));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    println!("listening on {}", listener.local_addr().unwrap());
    axum::serve(listener, app).await.unwrap();

    Ok(())
}

async fn generate_sticker(Path(username): Path<String>) -> Result<impl IntoResponse, StatusCode> {
    let qrcode = generate_qr(&username).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let (first_commit_date, first_commit_sha) = if let Some(info) = get_first_commit_info(&username)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    {
        info
    } else {
        return Err(StatusCode::NOT_FOUND);
    };

    let sticker = Sticker {
        username: &username,
        qrcode: &qrcode,
        first_commit_date: &first_commit_date,
        first_commit_sha: &first_commit_sha,
    };

    let svg_data = sticker.render().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let tree = FONT_DB
        .with(|db| {
            let opt = Options {
                fontdb: db.clone(),
                ..Options::default()
            };
            Tree::from_data(svg_data.as_bytes(), &opt)
        })
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let scale = 3.125;
    let pixmap_size = tree
        .size()
        .to_int_size()
        .scale_by(scale)
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;

    let mut pixmap = tiny_skia::Pixmap::new(pixmap_size.width(), pixmap_size.height())
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;

    let render_transform = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, render_transform, &mut pixmap.as_mut());

    let png_data = pixmap.encode_png().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((StatusCode::OK, [(header::CONTENT_TYPE, "image/png")], png_data))
}

fn generate_qr(username: &String) -> Result<String> {
    let url = format!("https://contribcard.cncf.io/{username}");
    let code = qrcode::QrCode::new(url.as_bytes())?;
    let svg = code
        .render()
        .min_dimensions(250, 250)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build();

    let svg = svg
        .strip_prefix("<?xml version=\"1.0\" standalone=\"yes\"?>")
        .unwrap_or(&svg);

    Ok(svg.to_string())
}

async fn get_first_commit_info(username: &str) -> Result<Option<(String, String)>> {
    let url = format!("https://contribcard.cncf.io/data/{username}.json");
    let resp = reqwest::get(&url).await?;

    if resp.status() != 200 {
        return Ok(None);
    }

    let info = match resp.json::<FirstCommit>().await {
        Ok(info) => info,
        Err(_) => {
            return Ok(None);
        }
    };

    let commit_info = if let Some(info) = info.first_commit {
        info
    } else {
        return Ok(None);
    };

    if commit_info.ts == 0 {
        return Ok(None);
    }

    let datetime = match DateTime::<Utc>::from_timestamp(commit_info.ts, 0) {
        Some(dt) => dt,
        None => return Ok(None),
    };

    let formatted_date = datetime.format("%Y-%m-%d").to_string();
    let sha = commit_info
        .sha
        .map(|s| s.chars().take(7).collect())
        .unwrap_or_default();

    Ok(Some((formatted_date, sha)))
}
