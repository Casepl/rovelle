package controlplane

import (
	"context"
	"fmt"
	"net/http"
	"time"
)

func CheckHTTPReady(ctx context.Context, readyURL string) error {
	request, err := http.NewRequestWithContext(ctx, "GET", readyURL, nil)

	if err != nil {
		return fmt.Errorf("create readiness GET request: %w", err)
	}

	response, err := http.DefaultTransport.RoundTrip(request)

	if err != nil {
		return fmt.Errorf("make readiness GET request: %w", err)
	}

	defer response.Body.Close()

	if response.StatusCode >= 200 && response.StatusCode < 300 {
		return nil
	}

	return fmt.Errorf("readiness check returned HTTP %d", response.StatusCode)
}

func WaitHTTPReady(ctx context.Context, readyURL string) error {
	err := CheckHTTPReady(ctx, readyURL)

	if err == nil {
		return nil
	}

	ticker := time.NewTicker(200 * time.Millisecond)

	defer ticker.Stop()

	for {
		select {
		case <-ticker.C:
			if CheckHTTPReady(ctx, readyURL) == nil {
				return nil
			}
		case <-ctx.Done():
			return ctx.Err()
		}
	}

}
