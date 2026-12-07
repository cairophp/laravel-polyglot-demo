# Laravel PHP, Laravel Go and Laravel Rust in one Cairo binary

Laravel now comes in three languages: PHP, [Go](https://laravel.com/blog/introducing-laravel-for-go)
and [Rust](https://laravel.com/blog/laravel-rust-and-laravel-cloud-for-every-framework).
This demo runs Laravel's own chirps app in all three inside one
[Cairo](https://github.com/cairophp/cairo) process, and has them call each other:

- Laravel PHP serves the requests and calls the Go and Rust apps **in process**,
  through their own routers, ORMs and JSON. There's no HTTP between them.
- One `APP_KEY`: each framework decrypts what the others encrypt, and Go and Rust
  accept PHP's bcrypt hashes.
- Go and Rust **call Laravel PHP back**. A background job of each renders a card
  through its own app, and that app's handler asks Laravel PHP for the author.

**[Watch the demo (video/demo.mp4, 2 minutes, with a voice-over)](video/demo.mp4)**

The three apps are the ones from Laravel's benchmark
([laravel/laravel-framework-benchmarking-2026](https://github.com/laravel/laravel-framework-benchmarking-2026)),
and they share one SQLite file with Laravel's 10 authors and 200 chirps.

## How it fits together

```
                 cairo (one process)
 ┌──────────────────────────────────────────────────────────┐
 │  HTTP ──> Laravel PHP (app/, on cairophp/laravel)         │
 │              │ Native\Lgo\request()   Native\Lrs\request()│
 │              v                        v                   │
 │           Laravel Go (go/)        Laravel Rust (rust/)     │
 │           App.ServeHTTP           Axum router, Tokio       │
 │              │ cairo.Call()           │ cairo::call()      │
 │              └──────> $app->handle('laravel.author_card') │
 │                                                            │
 │              one SQLite file, one APP_KEY                  │
 └──────────────────────────────────────────────────────────┘
```

- `go/` is a Go module that Cairo compiles in. It builds the Laravel Go app once with
  `laravel.New()` and runs a request through `App.ServeHTTP` for `Native\Lgo\request()`.
  It also exposes Laravel Go's `crypt` and `hash` packages, and a job worker
  (`cairo.OnStart`).
- `rust/` is the one Rust library of the binary (`cairo::module!`). It builds the Laravel
  Rust app with `Application::configure()`, boots it on a Tokio runtime of its own and
  calls its Axum router for `Native\Lrs\request()`. It also exposes the encrypter,
  bcrypt and a job worker (`start`).
- `app/` is Laravel's PHP chirps app on [cairophp/laravel](https://github.com/cairophp/laravel).
  The demo's routes are in `app/routes/api.php`, the handlers that Go and Rust call are in
  `app/server.php`, and the page is `app/resources/demo.html`.

## Run it

You need Linux with Go 1.27 or newer, rustup, Composer, git, a C compiler, the headers of
libcurl and libpq, and a thread-safe PHP with the embed SAPI. `make php` in a
[Cairo](https://github.com/cairophp/cairo) checkout builds one into `/opt/php-zts`, or set
`PHP_ZTS` to point at yours.

```sh
scripts/build.sh    # bin/cairo: Cairo v0.15.2 + go/ + rust/ (about 4 minutes the first time)
scripts/setup.sh    # Composer, .env and APP_KEY, the SQLite file, migrations, caches
scripts/serve.sh    # http://127.0.0.1:8000
```

`scripts/setup.sh` runs Composer and artisan with the PHP inside the binary (`bin/cairo php`).
`bin/cairo funcs` lists the functions that Go and Rust added, and the PHP name of each.

The page at `/` has a button for each action:

| Route | What it shows |
|---|---|
| `GET /api/v1/chirps/7` | Laravel PHP's own answer (Eloquent) |
| `GET /api/v1/go/chirps/7`, `/api/v1/go/chirps` | The same through Laravel Go |
| `GET /api/v1/rust/chirps/7`, `/api/v1/rust/chirps` | The same through Laravel Rust |
| `GET /api/v1/all/chirps/7` | All three at once, with `async()` |
| `GET /api/v1/crypto` | Crypt and bcrypt across the three, with one APP_KEY |
| `GET /api/v1/jobs/{go,rust}/{chirp}`, then `GET /api/v1/jobs/{id}` | A Go or Rust job that calls Laravel PHP back |

The video is a screen recording of this page and the code in VS Code, on a
laptop. `/?play=MS,MS,...&zoom=1.2` has the page press its buttons in order,
each after its wait. The voice-over is Kokoro's British male voice
(`bm_george`), spoken from `video/narration.json` by `video/voice.py` and laid
on the recording by `video/mix.py`, which also writes the captions
(`video/demo.srt`).

## What to know

- **Each app has its own environment.** The three frameworks read the same variable names
  with other meanings (`DB_CONNECTION`, `DATABASE_URL`, `APP_URL`), so the Go and Rust
  apps get theirs from the binding (`config.NewEnv`, `replace_env`). `APP_KEY` comes from
  the process environment, because Go and Rust don't read PHP's `.env`. `scripts/serve.sh`
  exports it.
- **Calls back into PHP happen outside the request.** Cairo refuses a call from Go or Rust
  into PHP made inside the request that waits for that Go or Rust code, when the app limits
  its requests in flight, as cairophp/laravel does. Such a call could wait forever for a
  place that the request itself holds. The jobs here run beside the requests, and their
  calls wait for nobody's request.
- **Rust calling PHP from an Axum handler** carries Cairo's call context in a request
  extension (`PhpCall` in `rust/src/lib.rs`). That needs `unsafe`, because the context
  is not `Send`, and it's valid only while the call runs.
- **Laravel Rust needs Rust 1.99.** The `cairo-builder` image of Cairo 0.15.2 has Rust
  1.97, so this demo builds from source with `scripts/build.sh`.
- Laravel Go and Laravel Rust are betas (go.laravel.com v0.1.1, laravel-rust 0.1.0).

## License

This repository's own code is MIT, see [LICENSE](LICENSE). The chirps apps in `app/`,
`go/chirper/` and `rust/src/chirper/` come from Laravel's benchmark repository, which has no
license file: see [NOTICE](NOTICE).
