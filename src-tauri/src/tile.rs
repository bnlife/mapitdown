use axum::{
    extract::Path,
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use std::net::TcpListener;
use tower_http::cors::CorsLayer;

async fn health_check() -> &'static str {
    "OK"
}

/// Serve a single tile from ArcGIS source.
///
/// Route: GET /{z}/{x}/{y}.png (MapLibre standard z/x/y order)
/// ArcGIS uses z/y/x order, so we flip x and y when constructing the upstream URL.
/// Returns JPEG bytes from ArcGIS World_Shaded_Relief.
async fn serve_tile(Path((z, x, y)): Path<(u32, u32, u32)>) -> Response {
    let url = format!(
        "https://server.arcgisonline.com/ArcGIS/rest/services/World_Shaded_Relief/MapServer/tile/{}/{}/{}",
        z, y, x   // ArcGIS order: z / y / x
    );

    match reqwest::get(&url).await {
        Ok(resp) if resp.status().is_success() => match resp.bytes().await {
            Ok(bytes) => Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, "image/jpeg")
                .body(axum::body::Body::from(bytes))
                .unwrap(),
            Err(_) => StatusCode::BAD_GATEWAY.into_response(),
        },
        Ok(resp) => StatusCode::from_u16(resp.status().as_u16())
            .unwrap_or(StatusCode::BAD_GATEWAY)
            .into_response(),
        Err(_) => StatusCode::BAD_GATEWAY.into_response(),
    }
}

/// Start the tile HTTP server on a dynamic port, spawn it in background,
/// and return the assigned port number.
pub async fn start_tile_server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("Failed to bind tile server");
    let port = listener.local_addr().unwrap().port();
    let tokio_listener = tokio::net::TcpListener::from_std(listener)
        .expect("Failed to convert to tokio listener");

    let cors = CorsLayer::new().allow_origin(tower_http::cors::Any);

    let app = Router::new()
        .route("/", get(health_check))
        .route("/{z}/{x}/{y}.png", get(serve_tile))
        .layer(cors);

    tokio::spawn(async move {
        axum::serve(tokio_listener, app)
            .await
            .expect("Tile server failed");
    });

    port
}
