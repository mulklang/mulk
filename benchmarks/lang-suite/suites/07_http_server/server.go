package main

import (
	"net/http"
	"os"
)

var payload = []byte(`{"message":"Hello, World!"}`)

func main() {
	port := os.Getenv("PORT")
	if port == "" {
		port = "8080"
	}
	mux := http.NewServeMux()
	mux.HandleFunc("/json", func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		_, _ = w.Write(payload)
	})
	_ = http.ListenAndServe("127.0.0.1:"+port, mux)
}
