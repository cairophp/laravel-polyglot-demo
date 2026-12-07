use laravel::pagination::Paginator;
use laravel::prelude::*;

use crate::chirper::models::Chirp;

pub async fn index() -> laravel::Result<Json<Paginator<Chirp>>> {
    let chirps = Chirp::query()
        .with(Chirp::author)
        .order_by(Chirp::id.desc())
        .paginate(50)
        .await?;

    Ok(Json(chirps))
}

pub async fn show(mut chirp: Chirp) -> laravel::Result<Json<Chirp>> {
    chirp.load(Chirp::author).await?;

    Ok(Json(chirp))
}

/// Laravel Rust loads the chirp with its ORM, then Laravel PHP renders the
/// author's card, in a fiber of a PHP thread of the same process.
pub async fn card(
    axum::Extension(php): axum::Extension<crate::PhpCall>,
    mut chirp: Chirp,
) -> Result<Json<serde_json::Value>, (laravel::http::StatusCode, String)> {
    let failed = |e: String| (laravel::http::StatusCode::BAD_GATEWAY, e);
    chirp.load(Chirp::author).await.map_err(|e| failed(e.to_string()))?;
    #[derive(serde::Serialize)]
    struct In {
        author_id: i64,
        from: &'static str,
    }
    let card: serde_json::Value = php
        .call(
            "laravel.author_card",
            &In {
                author_id: chirp.author_id,
                from: "laravel-rust",
            },
        )
        .map_err(|e| failed(format!("{}: {}", e.kind(), e.message())))?;
    Ok(Json(serde_json::json!({ "chirp": chirp, "card_from_php": card })))
}
