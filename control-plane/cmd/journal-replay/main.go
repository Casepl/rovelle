package main

import (
	"fmt"
	"os"

	controlplane "rovelle-control-plane"
)

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: journal-replay <path>")
		os.Exit(2)
	}

	environment, err := controlplane.ReplayJournal(os.Args[1])

	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}

	fmt.Printf("%s/%s %s\n", environment.Application, environment.Name, environment.DesiredRevision)
}
