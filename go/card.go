package laravelgo

import (
	"github.com/cairophp/cairo"
	"go.laravel.com/model"
	"go.laravel.com/web"

	"example.com/laravelgo/chirper/models"
)

// Card is a route of the Go app that asks the PHP app for something:
// Laravel Go loads the chirp with its ORM, then Laravel PHP renders the
// author's card (Eloquent, Str, Carbon), in a fiber of a PHP thread.
func Card(r *web.Request) *web.Response {
	chirp, err := model.Query[models.Chirp]().With("author").FromRoute(r, "chirp")
	if err != nil {
		return web.Fail(err)
	}
	var card map[string]any
	in := map[string]any{"author_id": chirp.AuthorID, "from": "laravel-go"}
	if err := cairo.Call(r.Context(), "laravel.author_card", in, &card); err != nil {
		return web.Fail(err)
	}
	return web.JSON(map[string]any{"chirp": chirp, "card_from_php": card})
}
