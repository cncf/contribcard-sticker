#![warn(clippy::all, clippy::pedantic)]

use anyhow::Result;
use axum::{
    Router,
    extract::Path,
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use resvg::tiny_skia;
use std::fs;
use std::sync::Arc;
use usvg::{Options, Tree, fontdb};

thread_local! {
    static FONT_DB: Arc<fontdb::Database> = {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        Arc::new(db)
    }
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
    let svg_data = {
        let template_path = "templates/sticker.svg";
        let template = fs::read_to_string(template_path).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        template.replace(
            r#"<text x="0" y="0" class="name">username</text>"#,
            &format!(r#"<text x="0" y="0" class="name">{username}</text>"#),
        )
    };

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
