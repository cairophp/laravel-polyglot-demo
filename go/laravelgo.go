// Package laravelgo puts a Laravel for Go app (Laravel's own chirps app
// from laravel/laravel-framework-benchmarking-2026) and pieces of the
// Laravel for Go framework inside a cairo binary, as native functions
// that the PHP Laravel app calls:
//
//	lgo.request   a whole HTTP request through the Laravel Go app, in process
//	lgo.decrypt   Laravel Go's crypt package on a value that PHP's Crypt made
//	lgo.encrypt   the other way: PHP's Crypt reads what Go made
//	lgo.check     Laravel Go's hash.Check on a bcrypt hash that PHP's Hash made
//	lgo.dispatch  queues a job for the Go worker, which calls Laravel PHP back
//
// And the other direction: the Go route /api/v1/chirps/{chirp}/card calls
// the PHP handler `laravel.author_card` with cairo.Call (jobs.go).
package laravelgo

import (
	"context"
	"errors"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"sync"

	"github.com/cairophp/cairo"
	laravel "go.laravel.com"
	"go.laravel.com/config"
	"go.laravel.com/db"
	"go.laravel.com/db/sqlite"
	"go.laravel.com/routing"

	"example.com/laravelgo/chirper/handlers/chirps"
)

func init() {
	cairo.Func("lgo.request", Request)
	cairo.QuickFunc("lgo.decrypt", Decrypt)
	cairo.QuickFunc("lgo.encrypt", Encrypt)
	cairo.Func("lgo.check", Check)
	cairo.QuickFunc("lgo.dispatch", Dispatch)
	cairo.OnStart(work)
}

// The Laravel Go app, built once for the process on its first request.
// It is safe for concurrent requests, as under its own server.
var app = sync.OnceValues(func() (*laravel.App, error) {
	return laravel.New(laravel.Options{
		// One process, one environment: Laravel PHP reads DB_CONNECTION
		// and DB_DATABASE, Laravel Go DATABASE_URL and DB_CONNECTION too,
		// with another meaning. So the Go app gets an environment of its
		// own, with the APP_KEY they share.
		Env: config.NewEnv(map[string]string{
			"APP_ENV":      "production",
			"APP_KEY":      os.Getenv("APP_KEY"),
			"APP_URL":      "http://laravel-go.internal",
			"DATABASE_URL": os.Getenv("LARAVEL_GO_DATABASE_URL"),
		}),
		Routes: laravel.Routes{
			Health: "/up",
			API: func(route *routing.Router, _ *config.Config) {
				route.Get("/v1/chirps", chirps.Index)
				route.Get("/v1/chirps/{chirp}", chirps.Show)
				route.Get("/v1/chirps/{chirp}/card", Card)
			},
		},
		Drivers: []db.Driver{sqlite.Driver},
	})
})

// HTTPIn is a request for the Go app, as PHP names it.
type HTTPIn struct {
	Method  string            `json:"method"`
	Path    string            `json:"path"`
	Headers map[string]string `json:"headers,omitempty"`
	Body    *string           `json:"body,omitempty"`
}

// HTTPOut is the Go app's answer.
type HTTPOut struct {
	Status  int               `json:"status"`
	Headers map[string]string `json:"headers"`
	Body    string            `json:"body"`
}

// The most a request body and an answer may be, both ways.
const maxBody = 8 << 20

// Request runs one HTTP request through the Laravel Go app, with no
// socket: its router, middleware, ORM and JSON, under the PHP request's
// context, so the PHP request's deadline is the Go handler's too.
func Request(ctx context.Context, in HTTPIn) (HTTPOut, error) {
	a, err := app()
	if err != nil {
		return HTTPOut{}, cairo.Error{Kind: "boot", Message: "the Laravel Go app did not start"}
	}
	if !strings.HasPrefix(in.Path, "/") || strings.HasPrefix(in.Path, "//") {
		return HTTPOut{}, cairo.Error{Kind: "arguments", Message: "path begins with one /"}
	}
	var body io.Reader = http.NoBody
	if in.Body != nil {
		if len(*in.Body) > maxBody {
			return HTTPOut{}, cairo.Error{Kind: "arguments", Message: "body is 8 MiB at most"}
		}
		body = strings.NewReader(*in.Body)
	}
	req := httptest.NewRequestWithContext(ctx, cmpOr(in.Method, http.MethodGet), in.Path, body)
	// Laravel Go answers only the host of its APP_URL.
	req.Host = "laravel-go.internal"
	for k, v := range in.Headers {
		req.Header.Set(k, v)
	}
	rec := &capped{ResponseRecorder: httptest.NewRecorder()}
	a.ServeHTTP(rec, req)
	if rec.over {
		return HTTPOut{}, cairo.Error{Kind: "too_large", Message: "the answer is over 8 MiB"}
	}
	out := HTTPOut{Status: rec.Code, Headers: map[string]string{}, Body: rec.Body.String()}
	for k := range rec.Header() {
		out.Headers[k] = rec.Header().Get(k)
	}
	return out, nil
}

// capped is a recorder that keeps no more than maxBody.
type capped struct {
	*httptest.ResponseRecorder
	over bool
}

func (c *capped) Write(p []byte) (int, error) {
	if c.Body.Len()+len(p) > maxBody {
		c.over = true
		return 0, errors.New("answer too large")
	}
	return c.ResponseRecorder.Write(p)
}

func cmpOr(a, b string) string {
	if a != "" {
		return a
	}
	return b
}
