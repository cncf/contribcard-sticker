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
use qrcode::render::svg;
use resvg::tiny_skia;
use std::sync::Arc;
use usvg::{Options, Tree, fontdb};

thread_local! {
    static FONT_DB: Arc<fontdb::Database> = {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(db)
    }
}

#[derive(Debug, Clone, Template)]
#[template(path = "sticker.svg")]
struct Sticker<'a> {
    username: &'a str,
    qrcode: &'a str,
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

    let sticker = Sticker {
        username: &username,
        qrcode: &qrcode,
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

    let scale = 2.0;
    let pixmap_size = tree.size().to_int_size().scale_by(scale).unwrap();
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
