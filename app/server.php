<?php

// The Cairo declaration of this app: `php artisan cairo:serve` runs
// `cairo serve server.php`, and so can a container or a service file.

declare(strict_types=1);

use App\Models\Author;
use Cairo\App;
use Cairo\Laravel\Runtime;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Str;

require __DIR__ . '/vendor/autoload.php';

// Boots this thread's Laravel app and reads config/cairo.php.
$runtime = Runtime::boot(__DIR__);

$app = new App();
$http = $app->http($runtime->address());

// What Laravel Go and Laravel Rust call in this app (cairo.Call in Go,
// cairo::call in Rust). It runs in a fiber of a PHP thread, as a request does.
$app->handle('laravel.author_card', function (array $in): array {
    $author = Author::findOrFail((int) ($in['author_id'] ?? 0));

    return [
        'title' => Str::headline($author->username),
        'chirps' => $author->hasMany(\App\Models\Chirp::class)->count(),
        'member_since' => $author->created_at->toFormattedDateString(),
        'asked_by' => $in['from'] ?? 'unknown',
        'rendered_by' => 'laravel-php ' . app()->version(),
    ];
});

// What the Go and Rust workers call when a job is done: the result waits
// in the cache for the page that dispatched it (GET /api/v1/jobs/{id}).
$app->handle('laravel.job_done', function (array $done): array {
    $id = (string) ($done['id'] ?? '');
    if (preg_match('/^[a-z0-9-]{1,64}$/D', $id) !== 1) {
        return ['ok' => false];
    }
    Cache::put('job:' . $id, [
        'from' => (string) ($done['from'] ?? ''),
        'status' => (int) ($done['status'] ?? 0),
        'ms' => (float) ($done['ms'] ?? 0),
        'error' => $done['error'] ?? null,
        'body' => json_decode((string) ($done['body'] ?? ''), true),
    ], 600);

    return ['ok' => true];
});

// Threads, requests in flight and recycling as configured; Laravel on $http.
$runtime->serve($app, $http);

return $app;
