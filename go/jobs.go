package laravelgo

import (
	"context"
	"fmt"
	"time"

	"github.com/cairophp/cairo"
)

// A job of the Go side: render a chirp's card through the Go app, whose
// handler asks the PHP app for the author's card, then hand the result to
// the PHP app. It runs on the worker below, beside the requests and outside
// them, so its calls into PHP wait for nobody's request (a call from inside
// the request that waits for it is refused by Cairo: it could wait forever
// for a place that request holds).
type Job struct {
	ID    string `json:"id"`
	Chirp int64  `json:"chirp"`
}

// At most this many jobs wait; dispatch refuses more.
var jobs = make(chan Job, 64)

// Dispatch queues a job without waiting.
func Dispatch(j Job) (bool, error) {
	if j.ID == "" || len(j.ID) > 64 || j.Chirp <= 0 {
		return false, cairo.Error{Kind: "arguments", Message: "id is 1 to 64 bytes and chirp is a positive id"}
	}
	select {
	case jobs <- j:
		return true, nil
	default:
		return false, cairo.Error{Kind: "busy", Message: "64 jobs are waiting already"}
	}
}

// work runs the jobs from the server's start to its stop.
func work(ctx context.Context) error {
	for {
		select {
		case <-ctx.Done():
			return nil
		case j := <-jobs:
			run(ctx, j)
		}
	}
}

func run(ctx context.Context, j Job) {
	ctx, cancel := context.WithTimeout(ctx, 10*time.Second)
	defer cancel()
	started := time.Now()
	out, err := Request(ctx, HTTPIn{Path: fmt.Sprintf("/api/v1/chirps/%d/card", j.Chirp)})
	done := map[string]any{"id": j.ID, "from": "laravel-go", "status": out.Status, "body": out.Body,
		"ms": float64(time.Since(started).Microseconds()) / 1000}
	if err != nil {
		done["error"] = err.Error()
	}
	var ack map[string]any
	_ = cairo.Call(ctx, "laravel.job_done", done, &ack)
}
