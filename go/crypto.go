package laravelgo

import (
	"context"
	"os"
	"sync"

	"github.com/cairophp/cairo"
	"go.laravel.com/crypt"
	"go.laravel.com/hash"
)

// The encrypter of the shared APP_KEY, made once.
var encrypter = sync.OnceValues(func() (*crypt.Encrypter, error) {
	return crypt.New(os.Getenv("APP_KEY"), crypt.AES256CBC)
})

// Payload is a value of Laravel's encrypter.
type Payload struct {
	Value string `json:"value"`
}

// Decrypt reads what PHP's Crypt::encryptString() wrote.
func Decrypt(in Payload) (string, error) {
	e, err := encrypter()
	if err != nil {
		return "", cairo.Error{Kind: "key", Message: "APP_KEY is not a key for aes-256-cbc"}
	}
	plain, err := e.DecryptString(in.Value)
	if err != nil {
		return "", cairo.Error{Kind: "invalid", Message: "the payload does not decrypt with APP_KEY"}
	}
	return plain, nil
}

// Encrypt writes what PHP's Crypt::decryptString() reads.
func Encrypt(in Payload) (string, error) {
	e, err := encrypter()
	if err != nil {
		return "", cairo.Error{Kind: "key", Message: "APP_KEY is not a key for aes-256-cbc"}
	}
	return e.EncryptString(in.Value), nil
}

// Password is a password and a hash of it.
type Password struct {
	Password string `json:"password"`
	Hashed   string `json:"hashed"`
}

// Check is Laravel Go's bcrypt check on a hash of PHP's Hash::make().
// Bcrypt takes tens of milliseconds, so it waits beside the PHP thread.
func Check(_ context.Context, in Password) (bool, error) {
	return hash.Check(in.Password, in.Hashed), nil
}
