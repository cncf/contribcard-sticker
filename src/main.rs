#![warn(clippy::all, clippy::pedantic)]

use std::{
    io::BufWriter,
    sync::{Arc, LazyLock},
    time::Duration,
};

use anyhow::{Context, Result};
use askama::Template;
use axum::{
    Router,
    extract::Path,
    http::{StatusCode, Uri, header},
    response::IntoResponse,
    routing::get,
};
use chrono::{DateTime, Utc};
use clap::Parser;
use qrcode::render::svg;
use reqwest::header::CONTENT_TYPE;
use resvg::tiny_skia;
use rust_embed::Embed;
use serde::Deserialize;
use tokio::{net::TcpListener, signal};
use tracing::{error, info};
use tracing_subscriber::EnvFilter;
use usvg::{Options, Tree, fontdb};

/// Default server listening address.
const DEFAULT_SERVER_ADDR: &str = "0.0.0.0:9000";

/// Minimum QR code dimension (in px) that keeps the code legible on the sticker.
const QR_CODE_MIN_DIMENSION_PX: u32 = 250;

/// Target print resolution in dots per inch.
const STICKER_DPI: u32 = 300;

/// Scale factor chosen to hit the sticker's target print resolution.
const STICKER_RENDER_SCALE: f32 = 3.125;

/// Command-line arguments.
#[derive(Debug, Parser)]
struct Cli {
    /// Address the server listens on.
    #[arg(long = "listen-addr", default_value = DEFAULT_SERVER_ADDR)]
    listen_addr: String,
}

/// Static file embedder using rust-embed.
///
/// Embeds all files from the static directory into the binary.
#[derive(Embed)]
#[folder = "static"]
struct StaticFile;

/// Main entry point for the service.
#[tokio::main]
async fn main() -> Result<()> {
    // Parse command-line arguments
    let cli = Cli::parse();

    // Setup logging
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| format!("{}=debug", env!("CARGO_CRATE_NAME")).into()),
        )
        .with_file(true)
        .with_line_number(true)
        .init();

    // Load HTTP client and fonts before serving requests to avoid first-request latency.
    LazyLock::force(&HTTP_CLIENT);
    LazyLock::force(&FONT_DB);

    // Setup and run the web server
    let router = Router::new()
        .route("/", get(index))
        .route("/static/{*file}", get(static_asset))
        .route("/{username}", get(sticker));
    let listener = TcpListener::bind(&cli.listen_addr).await?;
    info!("server started · listening on: {}", cli.listen_addr);
    if let Err(err) = axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        error!(?err, "server error");
        return Err(err.into());
    }
    info!("server stopped");

    Ok(())
}

/// Returns a future that completes when the program receives a shutdown signal.
///
/// Handles both ctrl+c and terminate signals for graceful shutdown.
async fn shutdown_signal() {
    // Setup ctrl+c signal handler.
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install ctrl+c signal handler");
    };

    #[cfg(unix)]
    // Setup terminate signal handler (Unix only).
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install terminate signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    // Wait for either ctrl+c or terminate signal.
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

// Handlers

/// Handler for the root path, serving the embedded index page.
#[tracing::instrument(skip_all)]
async fn index() -> impl IntoResponse {
    static_asset(Uri::from_static("/static/index.html")).await
}

/// Static file handler for embedded assets.
#[tracing::instrument(skip_all, fields(uri = %uri))]
async fn static_asset(uri: Uri) -> impl IntoResponse {
    // Extract file path from URI
    let path = uri.path().trim_start_matches("/static/");

    // Get file content and return it (if available)
    match StaticFile::get(path) {
        Some(file) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            let headers = [(CONTENT_TYPE, mime.as_ref())];
            (headers, file.data).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Handler to generate the sticker PNG for a given username.
#[tracing::instrument(skip_all, fields(username = %username))]
async fn sticker(Path(username): Path<String>) -> Result<impl IntoResponse, StatusCode> {
    // Get user's first commit info from contribcard API
    let Some(first_commit) = get_first_commit(&username)
        .await
        .map_err(|err| internal_error(err, "failed to fetch first commit data"))?
    else {
        return Err(StatusCode::NOT_FOUND);
    };

    // Generate QR code with link to user's Contribcard page
    let qr_code =
        generate_qr_code(&username).map_err(|err| internal_error(err, "failed to generate qr code"))?;

    // Render sticker SVG
    let sticker = Sticker {
        first_commit: &first_commit,
        qr_code: &qr_code,
        username: &username,
    };
    let sticker_svg = sticker
        .render()
        .map_err(|err| internal_error(err, "failed to render sticker svg"))?;

    // Convert sticker SVG to PNG
    let sticker_png = render_png_from_svg(&sticker_svg)
        .map_err(|err| internal_error(err, "failed to render sticker png"))?;

    Ok((StatusCode::OK, [(header::CONTENT_TYPE, "image/png")], sticker_png))
}

// Utility functions

/// Fetch the first commit information for a given username from the
/// contribcard API.
async fn get_first_commit(username: &str) -> Result<Option<FirstCommit>> {
    // Fetch Contribcard data
    let url = format!("https://contribcard.cncf.io/data/{username}.json");
    let resp = HTTP_CLIENT.get(&url).send().await?;
    if resp.status() != StatusCode::OK {
        return Ok(None);
    }

    // Extract first commit from Contribcard data
    let Ok(contribcard_data) = resp.json::<ContribcardData>().await else {
        return Ok(None);
    };
    let Some(first_commit) = contribcard_data.first_commit else {
        return Ok(None);
    };

    // Validate first commit data
    if first_commit.ts <= 0 || DateTime::<Utc>::from_timestamp(first_commit.ts, 0).is_none() {
        return Ok(None);
    }

    Ok(Some(first_commit))
}

/// Generate a QR code in SVG format that includes a link to the user's
/// Contribcard page.
fn generate_qr_code(username: &str) -> Result<String> {
    // Generate QR code SVG
    let url = format!("https://contribcard.cncf.io/{username}");
    let code = qrcode::QrCode::new(url.as_bytes())?;
    let qr_code_svg = code
        .render()
        .min_dimensions(QR_CODE_MIN_DIMENSION_PX, QR_CODE_MIN_DIMENSION_PX)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build();

    // Remove XML declaration for cleaner embedding
    let qr_code_svg = qr_code_svg
        .strip_prefix("<?xml version=\"1.0\" standalone=\"yes\"?>")
        .unwrap_or(&qr_code_svg)
        .to_string();

    Ok(qr_code_svg)
}

/// Render sticker SVG into PNG.
fn render_png_from_svg(svg_data: &str) -> Result<Vec<u8>> {
    // Parse the SVG into a render tree
    let opt = Options {
        fontdb: FONT_DB.clone(),
        ..Options::default()
    };
    let tree = Tree::from_data(svg_data.as_bytes(), &opt)?;

    // Compute a scaled output size that preserves SVG layout fidelity
    let pixmap_size = tree
        .size()
        .to_int_size()
        .scale_by(STICKER_RENDER_SCALE)
        .context("failed to scale pixmap size")?;

    // Allocate the raster surface and render the tree into it at the chosen scale
    let mut pixmap = tiny_skia::Pixmap::new(pixmap_size.width(), pixmap_size.height())
        .context("failed to allocate pixmap")?;
    let render_transform = tiny_skia::Transform::from_scale(STICKER_RENDER_SCALE, STICKER_RENDER_SCALE);
    resvg::render(&tree, render_transform, &mut pixmap.as_mut());

    // Encode the pixmap into PNG embedding DPI metadata
    let png_data = encode_png_with_dpi(&pixmap, STICKER_DPI)?;

    Ok(png_data)
}

/// Encode a pixmap to PNG with explicit DPI metadata in the pHYs chunk.
fn encode_png_with_dpi(pixmap: &tiny_skia::Pixmap, dpi: u32) -> Result<Vec<u8>> {
    // Convert DPI to pixels per meter (PNG pHYs chunk uses meters as the unit)
    // 1 inch = 0.0254 meters, so pixels/meter = pixels/inch × (1/0.0254)
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pixels_per_meter = (f64::from(dpi) * (1.0 / 0.0254)).round() as u32;

    // Create in-memory buffer for PNG output
    let mut png_data = Vec::new();
    let writer = BufWriter::new(&mut png_data);

    // Configure PNG encoder with pixmap dimensions
    let mut encoder = png::Encoder::new(writer, pixmap.width(), pixmap.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);

    // Write PNG header and get writer
    let mut writer = encoder.write_header().context("failed to write png header")?;

    // Write pHYs chunk with DPI metadata
    // Format: 4 bytes X-PPM + 4 bytes Y-PPM + 1 byte unit (all big-endian)
    let mut phys_data = Vec::with_capacity(9);
    phys_data.extend_from_slice(&pixels_per_meter.to_be_bytes()); // X pixels per meter
    phys_data.extend_from_slice(&pixels_per_meter.to_be_bytes()); // Y pixels per meter
    phys_data.push(1); // Unit: 1 = meters
    writer
        .write_chunk(png::chunk::pHYs, &phys_data)
        .context("failed to write phys chunk")?;

    // Write image data (pixmap stores data as RGBA)
    writer
        .write_image_data(pixmap.data())
        .context("failed to write image data")?;

    // Finish writing and return the PNG bytes
    drop(writer);
    Ok(png_data)
}

/// Log an error and convert it into an internal server error response.
fn internal_error(err: impl std::fmt::Debug, message: &str) -> StatusCode {
    error!(?err, "{}", message);
    StatusCode::INTERNAL_SERVER_ERROR
}

// Template and data structures

/// Sticker SVG template.
#[derive(Debug, Clone, Template)]
#[template(path = "sticker.svg")]
struct Sticker<'a> {
    first_commit: &'a FirstCommit,
    qr_code: &'a str,
    username: &'a str,
}

/// Contribcard API response data.
#[derive(Debug, Deserialize)]
struct ContribcardData {
    first_commit: Option<FirstCommit>,
}

/// Information about the user's first commit
#[derive(Debug, Deserialize)]
struct FirstCommit {
    sha: Option<String>,
    ts: i64,
}

impl FirstCommit {
    /// Format the commit timestamp as YYYY-MM-DD for sticker output.
    fn formatted_date(&self) -> String {
        DateTime::<Utc>::from_timestamp(self.ts, 0)
            .map(|datetime| datetime.format("%Y-%m-%d").to_string())
            .unwrap_or_default()
    }

    /// Return the seven-character prefix of the commit SHA, if any.
    fn short_sha(&self) -> String {
        self.sha
            .as_deref()
            .map(|value| value.chars().take(7).collect())
            .unwrap_or_default()
    }
}

/// HTTP client configured for Contribcard requests.
static HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("failed to build contribcard client")
});

/// Font database shared across requests.
static FONT_DB: LazyLock<Arc<fontdb::Database>> = LazyLock::new(|| {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    Arc::new(db)
});
