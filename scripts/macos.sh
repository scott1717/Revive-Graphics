#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 scripts/desktop.py "$(basename "$0" .sh)" "$@"
