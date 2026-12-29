#!/usr/bin/env bash
# Run only the checked-in gateway applications. Never run testdata/rules.
set -euo pipefail
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
check() { python3 -B check.py "$@"; }
"${CC:-cc}" -std=c11 -Wall -Wextra -Werror c/*.c -o "$out/c-gateway"
check "$out/c-gateway"
"${CXX:-c++}" -std=c++17 -Wall -Wextra -Werror cpp/*.cpp -o "$out/cpp-gateway"
check "$out/cpp-gateway"
(cd go && GOWORK=off go build -o "$out/go-gateway" .)
check "$out/go-gateway"
if command -v javac >/dev/null; then
    javac -d "$out/java" java/*.java
else
    java -m jdk.compiler/com.sun.tools.javac.Main -d "$out/java" java/*.java
fi
check java -cp "$out/java" Main
check node js/main.mjs
check python3 -B python/main.py
rustc --edition 2021 -D warnings rust/src/main.rs -o "$out/rust-gateway"
check "$out/rust-gateway"
tsc --strict --module commonjs --target ES2022 --outDir "$out/ts" ts/main.ts
check node "$out/ts/main.js"
