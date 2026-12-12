package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"log"
	"net"
	"net/http"
	"net/http/httputil"
	"net/url"
	"os"
	controlplane "rovelle-control-plane"
	"strconv"
	"sync"
	"sync/atomic"
	"time"
)

func main() {
	flags := flag.NewFlagSet("local-gateway", flag.ContinueOnError)
	flags.SetOutput(os.Stderr)
	listen := flags.String("listen", "", "gateway listen address (host:port)")
	aURL := flags.String("a-url", "", "revision A upstream HTTP(S) URL")
	bURL := flags.String("b-url", "", "revision B upstream HTTP(S) URL")
	flags.Usage = func() {
		fmt.Fprintln(os.Stderr, "usage: local-gateway --listen <host:port> --a-url <url> --b-url <url> <journal> <a-revision> <b-revision>")
		fmt.Fprintln(os.Stderr, "All three flags are required. Readiness is checked at /readyz on each upstream.")
		flags.PrintDefaults()
	}
	if err := flags.Parse(os.Args[1:]); err != nil {
		if errors.Is(err, flag.ErrHelp) {
			return
		}
		flags.Usage()
		os.Exit(2)
	}
	if flags.NArg() != 3 || flags.Arg(0) == "" || flags.Arg(1) == "" || flags.Arg(2) == "" {
		fmt.Fprintln(os.Stderr, "expected <journal> <a-revision> <b-revision>")
		flags.Usage()
		os.Exit(2)
	}
	journalPath, revisionA, revisionB := flags.Arg(0), flags.Arg(1), flags.Arg(2)
	if err := validateListen(*listen); err != nil {
		fmt.Fprintln(os.Stderr, "--listen:", err)
		flags.Usage()
		os.Exit(2)
	}
	target, err := parseHTTPURL("--a-url", *aURL)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		flags.Usage()
		os.Exit(2)
	}
	targetB, err := parseHTTPURL("--b-url", *bURL)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		flags.Usage()
		os.Exit(2)
	}
	readinessPath := &url.URL{Path: "/readyz"}
	readyA := target.ResolveReference(readinessPath).String()
	readyB := targetB.ResolveReference(readinessPath).String()

	env, err := controlplane.ReplayJournal(journalPath)

	if err != nil {
		log.Fatal(err)
	}

	fmt.Println(env.DesiredRevision)

	proxy := httputil.NewSingleHostReverseProxy(target)

	proxyB := httputil.NewSingleHostReverseProxy(targetB)

	var active atomic.Pointer[httputil.ReverseProxy]
	var initial *httputil.ReverseProxy

	switch env.DesiredRevision {
	case revisionA:
		initial = proxy
	case revisionB:
		initial = proxyB
	default:
		log.Fatalf("unknown revision in journal: %s", env.DesiredRevision)
	}
	initialReady := readyA
	if initial == proxyB {
		initialReady = readyB
	}
	mux := newGatewayHandler(initial, initialReady, active.Load, active.CompareAndSwap)

	var activationMu sync.Mutex
	mux.HandleFunc("POST /activate/{version}", func(w http.ResponseWriter, r *http.Request) {
		var revision, readyURL string
		var nextProxy *httputil.ReverseProxy

		switch r.PathValue("version") {
		case "a":
			revision, readyURL, nextProxy = revisionA, readyA, proxy
		case "b":
			revision, readyURL, nextProxy = revisionB, readyB, proxyB
		default:
			http.NotFound(w, r)
			return
		}
		ctx, cancel := context.WithTimeout(r.Context(), 2*time.Second)
		defer cancel()

		err := controlplane.CheckHTTPReady(ctx, readyURL)

		if err != nil {
			http.Error(w, err.Error(), http.StatusServiceUnavailable)
			return
		}

		activationMu.Lock()
		defer activationMu.Unlock()
		nextEnv, err := env.PromoteRevision(journalPath, revision)

		if err != nil {
			http.Error(w, err.Error(), http.StatusInternalServerError)
			return
		}

		env = nextEnv

		active.Store(nextProxy)
		w.WriteHeader(http.StatusNoContent)
	})
	log.Fatal(http.ListenAndServe(*listen, mux))

}

func newGatewayHandler(initial *httputil.ReverseProxy, initialReady string, load func() *httputil.ReverseProxy, compareAndSwap func(*httputil.ReverseProxy, *httputil.ReverseProxy) bool) *http.ServeMux {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /", func(w http.ResponseWriter, r *http.Request) {
		selected := load()
		if selected == nil {
			ctx, cancel := context.WithTimeout(r.Context(), 2*time.Second)
			err := controlplane.CheckHTTPReady(ctx, initialReady)
			cancel()
			if err != nil {
				http.Error(w, err.Error(), http.StatusServiceUnavailable)
				return
			}
			if !compareAndSwap(nil, initial) {
				selected = load()
			} else {
				selected = initial
			}
		}
		selected.ServeHTTP(w, r)
	})
	return mux
}

func validateListen(address string) error {
	host, port, err := net.SplitHostPort(address)
	if err != nil || host == "" {
		return fmt.Errorf("expected host:port")
	}
	n, err := strconv.Atoi(port)
	if err != nil || n < 1 || n > 65535 {
		return fmt.Errorf("port must be a number from 1 to 65535")
	}
	return nil
}

func parseHTTPURL(name, raw string) (*url.URL, error) {
	u, err := url.Parse(raw)
	if err != nil || u == nil || !u.IsAbs() || (u.Scheme != "http" && u.Scheme != "https") || u.Hostname() == "" || u.User != nil || u.Fragment != "" {
		return nil, fmt.Errorf("%s: expected an absolute HTTP(S) URL", name)
	}
	if port := u.Port(); port != "" {
		n, err := strconv.Atoi(port)
		if err != nil || n < 1 || n > 65535 {
			return nil, fmt.Errorf("%s: port must be a number from 1 to 65535", name)
		}
	}
	return u, nil
}
