package main

import (
	"context"
	"fmt"
	"os"
	controlplane "rovelle-control-plane"
	"time"
)

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: local-check <ready-url>")
		os.Exit(2)
	}

	ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
	err := controlplane.CheckHTTPReady(ctx, os.Args[1])

	cancel()

	if err != nil {
		fmt.Fprintln(os.Stderr, "not ready", err)
		os.Exit(1)
	}

	fmt.Fprintln(os.Stdout, "ready")
	os.Exit(0)
}
