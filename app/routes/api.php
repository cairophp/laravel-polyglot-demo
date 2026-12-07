<?php

use App\Http\Controllers\ChirpController;
use App\Models\Chirp;
use App\Polyglot\Bridge;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Facades\Crypt;
use Illuminate\Support\Facades\Hash;
use Illuminate\Support\Facades\Route;
use Illuminate\Support\Str;

use function Cairo\async;
use function Cairo\await;

// Laravel PHP's own chirps API (Laravel's benchmark app, unchanged).
Route::get('/chirps', [ChirpController::class, 'index']);
Route::get('/chirps/{chirp}', [ChirpController::class, 'show']);

// Laravel Go and Laravel Rust, in this process, through their own routers.
Route::get('/go/chirps', fn () => Bridge::forward('go', '/api/v1/chirps'));
Route::get('/go/chirps/{id}', fn (int $id) => Bridge::forward('go', "/api/v1/chirps/{$id}"));
Route::get('/rust/chirps', fn () => Bridge::forward('rust', '/api/v1/chirps'));
Route::get('/rust/chirps/{id}', fn (int $id) => Bridge::forward('rust', "/api/v1/chirps/{$id}"));

// One chirp from all three frameworks: PHP's Eloquent here, Go and Rust at
// once beside it (each suspends only its fiber while it waits).
Route::get('/all/chirps/{id}', function (int $id) {
    $started = hrtime(true);
    $go = async(fn () => \Native\Lgo\request(method: 'GET', path: "/api/v1/chirps/{$id}"));
    $rust = async(fn () => \Native\Lrs\request(method: 'GET', path: "/api/v1/chirps/{$id}"));
    $php = Chirp::with('author')->findOrFail($id);

    return [
        'php' => $php,
        'go' => json_decode(await($go)['body'], true),
        'rust' => json_decode(await($rust)['body'], true),
        'ms' => round((hrtime(true) - $started) / 1e6, 2),
    ];
});

// The same APP_KEY, three encrypters, one bcrypt hash.
Route::get('/crypto', function () {
    $secret = 'token-' . bin2hex(random_bytes(4));
    $fromPhp = Crypt::encryptString($secret);
    $hash = Hash::make('correct horse');

    return [
        'go_decrypts_php' => \Native\Lgo\decrypt($fromPhp) === $secret,
        'rust_decrypts_php' => \Native\Lrs\decrypt($fromPhp) === $secret,
        'php_decrypts_go' => Crypt::decryptString(\Native\Lgo\encrypt($secret)) === $secret,
        'php_decrypts_rust' => Crypt::decryptString(\Native\Lrs\encrypt($secret)) === $secret,
        'go_decrypts_rust' => \Native\Lgo\decrypt(\Native\Lrs\encrypt($secret)) === $secret,
        'go_checks_php_bcrypt' => \Native\Lgo\check('correct horse', $hash),
        'rust_checks_php_bcrypt' => \Native\Lrs\check('correct horse', $hash),
        'go_refuses_wrong_password' => ! \Native\Lgo\check('wrong', $hash),
    ];
});

// A job for the Go or Rust worker: it renders the chirp's card through its
// own app, which calls Laravel PHP (laravel.author_card in server.php), and
// hands the result back to Laravel PHP (laravel.job_done).
Route::get('/jobs/{lang}/{chirp}', function (string $lang, int $chirp) {
    $id = (string) Str::uuid();
    match ($lang) {
        'go' => \Native\Lgo\dispatch(id: $id, chirp: $chirp),
        'rust' => \Native\Lrs\dispatch(id: $id, chirp: $chirp),
        default => abort(404),
    };

    return ['id' => $id, 'queued_on' => 'laravel-' . $lang];
})->whereIn('lang', ['go', 'rust']);

Route::get('/jobs/{id}', function (string $id) {
    return Cache::get('job:' . $id) ?? response()->json(['pending' => true], 202);
})->where('id', '[a-z0-9-]{1,64}');
