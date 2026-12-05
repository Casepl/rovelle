package main

import (
	"fmt"
	"os"
	"os/exec"
	controlplane "rovelle-control-plane"
)

// local-run-journal <rovelle-bin> <launcher-bin> <journal> <store> <ready-url> -- <program> [args...]
func main() {
	if len(os.Args) < 9 || os.Args[7] != "--" {
		fmt.Fprintln(os.Stderr, "usage: local-run-journal <journal> <rovelle-bin> <store> <target> <launcher-bin> <ready-url> -- <program> [args...]")
		os.Exit(2)
	}

	env, err := controlplane.ReplayJournal(os.Args[1])

	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}

	cmd := exec.Command(os.Args[2], "manifest", "restore", os.Args[3], env.DesiredRevision, os.Args[4])
	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	error := cmd.Run()

	if error != nil {
	fmt.Fprintln(os.Stderr, error)
		os.Exit(1)
	}

	launchArguments := append([]string{os.Args[4]}, os.Args[6:]...)
	launcher := exec.Command(os.Args[5], launchArguments...)

	launcher.Stdout = os.Stdout
	launcher.Stderr = os.Stderr
	error = launcher.Run()

	if error != nil {
		fmt.Fprintln(os.Stderr, error)
		os.Exit(1)
	}

}
