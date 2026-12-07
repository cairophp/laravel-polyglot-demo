<?php

declare(strict_types=1);

namespace App\Polyglot;

use Illuminate\Http\Response;

/**
 * The PHP side of the prototype: Laravel PHP calling Laravel's Go and Rust
 * apps that are linked into the same cairo binary, as native functions.
 */
final class Bridge
{
    /**
     * A request for the Laravel Go app (`lgo`) or the Laravel Rust app (`lrs`),
     * answered as a Laravel response.
     */
    public static function forward(string $app, string $path): Response
    {
        $answer = match ($app) {
            'go' => \Native\Lgo\request(method: 'GET', path: $path, headers: ['Accept' => 'application/json']),
            'rust' => \Native\Lrs\request(method: 'GET', path: $path, headers: ['Accept' => 'application/json']),
        };

        return new Response($answer['body'], $answer['status'], [
            'Content-Type' => $answer['headers']['Content-Type'] ?? $answer['headers']['content-type'] ?? 'application/json',
            'X-Served-By' => 'laravel-' . $app . ', in process',
        ]);
    }
}
