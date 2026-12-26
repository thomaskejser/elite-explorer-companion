#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/overlay"

if [ "${1:-}" = "--installer" ]; then
    dotnet build -c Release installer
else
    cargo build --release
fi
