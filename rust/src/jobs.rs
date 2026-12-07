//! A job of the Rust side: render a chirp's card through the Rust app,
//! whose handler asks the PHP app for the author's card, then hand the
//! result to the PHP app. It runs on the worker that the server starts,
//! beside the requests and outside them, so its calls into PHP wait for
//! nobody's request (a call from inside the request that waits for it is
//! refused by Cairo: it could wait forever for a place that request holds).

use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{request, HttpIn};

#[derive(Deserialize)]
pub struct Job {
    id: String,
    chirp: i64,
}

#[derive(Serialize)]
struct Done<'a> {
    id: &'a str,
    from: &'static str,
    status: u16,
    body: String,
    ms: f64,
    error: Option<String>,
}

/// At most 64 jobs wait; dispatch refuses more.
fn queue() -> &'static (SyncSender<Job>, Mutex<Receiver<Job>>) {
    static Q: OnceLock<(SyncSender<Job>, Mutex<Receiver<Job>>)> = OnceLock::new();
    Q.get_or_init(|| {
        let (tx, rx) = sync_channel(64);
        (tx, Mutex::new(rx))
    })
}

/// Queues a job without waiting.
pub fn dispatch(job: Job) -> Result<bool, cairo::Error> {
    if job.id.is_empty() || job.id.len() > 64 || job.chirp <= 0 {
        return Err(cairo::Error::new("arguments", "id is 1 to 64 bytes and chirp is a positive id"));
    }
    match queue().0.try_send(job) {
        Ok(()) => Ok(true),
        Err(TrySendError::Full(_)) => Err(cairo::Error::new("busy", "64 jobs are waiting already")),
        Err(TrySendError::Disconnected(_)) => Err(cairo::Error::new("internal", "the worker is gone")),
    }
}

/// Runs the jobs from the server's start to its stop.
pub fn work(ctx: &cairo::Context) -> Result<(), cairo::Error> {
    let rx = queue().1.lock().map_err(|_| cairo::Error::new("internal", "queue poisoned"))?;
    while !ctx.done() {
        let job = match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(job) => job,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let started = Instant::now();
        let out = request(
            ctx,
            HttpIn {
                method: None,
                path: format!("/api/v1/chirps/{}/card", job.chirp),
                headers: None,
                body: None,
            },
        );
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        let done = match out {
            Ok(out) => Done { id: &job.id, from: "laravel-rust", status: out.status, body: out.body, ms, error: None },
            Err(e) => Done {
                id: &job.id,
                from: "laravel-rust",
                status: 0,
                body: String::new(),
                ms,
                error: Some(format!("{}: {}", e.kind(), e.message())),
            },
        };
        let _: Result<serde_json::Value, _> = cairo::call(ctx, "laravel.job_done", &done);
    }
    Ok(())
}
