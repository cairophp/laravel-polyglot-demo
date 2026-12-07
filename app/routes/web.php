<?php

use Illuminate\Support\Facades\Route;

// The demo page: buttons that call the routes of routes/api.php.
Route::get('/', fn () => response(file_get_contents(resource_path('demo.html')))
    ->header('Content-Type', 'text/html; charset=utf-8'));
