package controlplane

import (
	"context"
	"os"
	"os/exec"
)

func RunLocalApplication(ctx context.Context, directory, program string, args ...string) error {
	cmd := exec.CommandContext(ctx, program, args...)
	cmd.Dir = directory
	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	error := cmd.Run()

	return error
}
