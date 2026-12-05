package main

import (
	"fmt"
	"os"
	"context"
	"os/signal"
	controlplane "rovelle-control-plane"
)

func main() {
	if len(os.Args) < 4 || os.Args[2] != "--" {
		fmt.Fprintln(os.Stderr, "usage: local-run <directory> -- <program> [args...]")
		os.Exit(2)
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()

	err := controlplane.RunLocalApplication(ctx, os.Args[1], os.Args[3], os.Args[4:]...)


	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
