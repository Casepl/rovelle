package main

import (
	"context"
	"fmt"
	"os"
	"os/signal"
	controlplane "rovelle-control-plane"
	"time"
)

func main() {
	if len(os.Args) < 5 || os.Args[3] != "--" {
		fmt.Fprintln(os.Stderr, "local-run-ready <directory> <ready-url> -- <program> [args...]")
		os.Exit(2)
	}

	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt)
	defer stop()

	processCtx, cancelProcess := context.WithCancel(ctx)

	done := make(chan error, 1)

	go func() {
		done <- controlplane.RunLocalApplication(processCtx, os.Args[1], os.Args[4], os.Args[5:]...)
		cancelProcess()
	}()

	checkCtx, cancelCtx := context.WithTimeout(processCtx, 15*time.Second)

	readyErr := controlplane.WaitHTTPReady(checkCtx, os.Args[2])
	cancelCtx()

	if readyErr != nil {
		select {
		case processErr := <-done:
			if processErr != nil {
				fmt.Fprintln(os.Stderr, processErr)
			} else {
				fmt.Fprintln(os.Stderr, "process exited before readiness")
			}
		default:
			cancelProcess()
			<-done
			fmt.Fprintln(os.Stderr, readyErr)
		}
		os.Exit(1)
	}

	fmt.Fprintln(os.Stdout, "ready")

	err := <-done

	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}

}
