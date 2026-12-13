#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
go -C control-plane build -o "$tmp/replay" ./cmd/journal-replay
cargo build --quiet --manifest-path agent/Cargo.toml --example assignment --target-dir "$tmp/target"
id=799484352c735c4a492bf4bc69d62c0e3e75a446a93f88350f7674fa553b258c
for env in local prod; do
    printf '{"type":"revision_promoted","application":"demo","environment":"%s","revision":"%s"}\n' "$env" "$id" > "$tmp/journal"
    "$tmp/replay" "$tmp/journal" > "$tmp/line"
    cat "$tmp/line"
    status=0
    result=$("$tmp/target/debug/examples/assignment" < "$tmp/line" 2>&1) || status=$?
    printf '%s\nexit=%s\n' "$result" "$status"
    if [ "$env" = local ]; then
        test "$status" = 0 && test "$result" = "принято $id" || exit 1
    else
        test "$status" = 1 && test "$result" = "отказ: ожидалось demo/local, получено demo/prod" || exit 1
    fi
done
