//! Laravel for Rust inside a cairo binary, as native functions that the
//! PHP Laravel app calls:
//!
//! - `lrs.request`: a whole HTTP request through Laravel's Rust chirps app
//!   (its Axum router, middleware, ORM, JSON), in process, no socket
//! - `lrs.decrypt` / `lrs.encrypt`: Laravel Rust's encrypter on values of
//!   PHP's `Crypt`, with the APP_KEY both apps share
//! - `lrs.check`: Laravel Rust's bcrypt check on a hash of PHP's `Hash`
//! - `lrs.dispatch`: queues a job for the Rust worker, which calls Laravel PHP back
//!
//! And back: the Rust route `/api/v1/chirps/{chirp}/card` calls the PHP
//! handler `laravel.author_card` with `cairo::call` (run by the jobs).

mod chirper;
mod crypto;
mod jobs;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use http_body_util::BodyExt;
use laravel::config::Env;
use laravel::Application;
use serde::{Deserialize, Serialize};
use tower::ServiceExt;

cairo::module! {
    waits "lrs.request" => request,
    quick "lrs.decrypt" => crypto::decrypt,
    quick "lrs.encrypt" => crypto::encrypt,
    waits "lrs.check" => crypto::check,
    quick "lrs.dispatch" => jobs::dispatch,
    start "lrs.worker" => jobs::work,
}

/// The runtime that the Laravel Rust app runs on: Laravel Rust is async
/// (Tokio), and a function that waits runs on a thread of Go's, which
/// blocks on it until the answer is there.
fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("a Tokio runtime")
    })
}

/// The app's router, built and booted once for the process.
fn router() -> Result<&'static axum::Router, cairo::Error> {
    static APP: OnceLock<Result<axum::Router, String>> = OnceLock::new();
    APP.get_or_init(|| {
        runtime().block_on(async {
            // One process, one environment, and Laravel PHP's .env is in the
            // working directory: the Rust app gets an environment of its own.
            let env = Env::from_iter([
                ("APP_ENV", "production".to_string()),
                ("APP_KEY", std::env::var("APP_KEY").unwrap_or_default()),
                (
                    "DATABASE_URL",
                    std::env::var("LARAVEL_RUST_DATABASE_URL").unwrap_or_default(),
                ),
            ]);
            let app = Application::configure()
                .replace_env(env)
                .with_routing(|routing, _| {
                    routing
                        .api(chirper::routes::api::routes)
                        .api_prefix("/api/v1")
                        .routes(|route| {
                            route.get("/up", async || laravel::http::StatusCode::OK);
                        });
                })
                .try_create()
                .map_err(|e| e.to_string())?;
            app.boot().await.map_err(|e| e.to_string())?;
            Ok(app.into_router())
        })
    })
    .as_ref()
    .map_err(|e| cairo::Error::new("boot", format!("the Laravel Rust app did not start: {e}")))
}

#[derive(Deserialize)]
pub struct HttpIn {
    method: Option<String>,
    path: String,
    headers: Option<BTreeMap<String, String>>,
    body: Option<String>,
}

#[derive(Serialize)]
pub struct HttpOut {
    status: u16,
    headers: BTreeMap<String, String>,
    body: String,
}

const MAX_BODY: usize = 8 << 20;

/// The call that a request of the Rust app was made under, for a handler
/// that calls PHP back. A `cairo::Context` borrows Cairo's call and is not
/// `Send`; Axum wants a `Send + Sync` extension. It is valid while
/// `request` waits in `block_on`, which is as long as the handler runs:
/// a handler that spawned a task which outlived its request must not use it.
#[derive(Clone, Copy)]
pub struct PhpCall(*const cairo::Context<'static>);
// SAFETY: see above; Cairo's call may be made from any thread.
unsafe impl Send for PhpCall {}
unsafe impl Sync for PhpCall {}

impl PhpCall {
    pub fn call<In: Serialize, Out: serde::de::DeserializeOwned>(
        &self,
        name: &str,
        input: &In,
    ) -> Result<Out, cairo::Error> {
        // SAFETY: the context outlives the request (see the type).
        let ctx = unsafe { &*self.0 };
        // cairo::call blocks this thread until PHP has answered.
        tokio::task::block_in_place(|| cairo::call(ctx, name, input))
    }
}

/// One HTTP request through the Laravel Rust app, with no socket, given no
/// more time than the PHP request has left.
pub fn request(ctx: &cairo::Context, input: HttpIn) -> Result<HttpOut, cairo::Error> {
    let router = router()?.clone();
    if !input.path.starts_with('/') || input.path.starts_with("//") {
        return Err(cairo::Error::new("arguments", "path begins with one /"));
    }
    let body = input.body.unwrap_or_default();
    if body.len() > MAX_BODY {
        return Err(cairo::Error::new("arguments", "body is 8 MiB at most"));
    }
    let mut req = axum::http::Request::builder()
        .method(input.method.as_deref().unwrap_or("GET"))
        .uri(&input.path);
    for (k, v) in input.headers.unwrap_or_default() {
        req = req.header(k, v);
    }
    let mut req = req
        .body(axum::body::Body::from(body))
        .map_err(|_| cairo::Error::new("arguments", "not an HTTP request"))?;
    // SAFETY: the lifetime is widened only for the extension; see PhpCall.
    let call: *const cairo::Context<'static> = (ctx as *const cairo::Context<'_>).cast();
    req.extensions_mut().insert(PhpCall(call));

    let limit = ctx.remaining().unwrap_or(std::time::Duration::from_secs(30));
    let run = async move {
        let res = router.oneshot(req).await.map_err(|_| "router")?;
        let (parts, body) = res.into_parts();
        let bytes = http_body_util::Limited::new(body, MAX_BODY)
            .collect()
            .await
            .map_err(|_| "body")?
            .to_bytes();
        Ok::<_, &str>((parts, bytes))
    };
    let (parts, bytes) = runtime()
        .block_on(async { tokio::time::timeout(limit, run).await })
        .map_err(|_| cairo::Error::new("deadline_exceeded", "the Rust app took longer than the request may"))?
        .map_err(|what| cairo::Error::new("internal", format!("the Rust app's {what} failed")))?;
    let headers = parts
        .headers
        .iter()
        .filter_map(|(k, v)| v.to_str().ok().map(|v| (k.to_string(), v.to_string())))
        .collect();
    Ok(HttpOut {
        status: parts.status.as_u16(),
        headers,
        body: String::from_utf8_lossy(&bytes).into_owned(),
    })
}

