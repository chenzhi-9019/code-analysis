#!/usr/bin/env bash
# 重新生成 testdata/regression/golden/*.json。实现体在 update_golden.py，本脚本只做入口。
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q -p code-analy-cli
exec python3 scripts/update_golden.py "$@"
