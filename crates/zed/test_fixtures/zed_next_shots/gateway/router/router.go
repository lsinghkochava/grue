package router

import "net/http"

// New returns the gateway routes.
func New() *http.ServeMux {
	return http.NewServeMux()
}
