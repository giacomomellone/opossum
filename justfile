# Run just gui for the full desktop app or just web for the browser.
[private]
default:
    @echo 'Start here → just gui (desktop) or just web (browser)'
    @echo 'Both manage the backend. Stop with Ctrl+C. Use a trusted network (0.0.0.0:8001).'
    @echo
    @just --list --unsorted

# Open the desktop app and start or reuse the backend
[group('Launch OPOSSUM')]
gui: (_launch "desktop")

# Serve http://localhost:8085 and start or reuse the backend
[group('Launch OPOSSUM')]
web: (_launch "web")

# Check dependencies without installing anything
[group('Setup')]
doctor:
    #!/usr/bin/env bash
    failed=0
    for tool in cargo rustc rustup python3 dx dot; do
        command -v "$tool" || { echo "Missing $tool (install Rust, Python, Graphviz and run just setup-gui)"; failed=1; }
    done
    rustup target list --installed | grep -qx wasm32-unknown-unknown || { echo "Run just setup-gui for web support"; failed=1; }
    exit "$failed"

# Install missing Dioxus and WebAssembly tooling
[group('Setup')]
setup-gui:
    command -v dx || cargo install dioxus-cli --version 0.7.10 --locked
    rustup target add wasm32-unknown-unknown

# API only on 0.0.0.0:8001. Use a trusted network.
[group('Separate processes for debugging')]
backend: build
    ./target/debug/opossum_backend

# Desktop client only. Start just backend in another terminal first.
[group('Separate processes for debugging')]
frontend:
    cd opossum_gui && dx serve --platform desktop

_launch mode:
    #!/usr/bin/env python3
    import json, os, signal, socket, subprocess, shutil, time, urllib.request
    from pathlib import Path
    mode = "{{mode}}"
    if not shutil.which("dx"):
        raise SystemExit("Missing dx. Run just setup-gui")
    def occupied(port):
        with socket.socket() as sock:
            return sock.connect_ex(("127.0.0.1", port)) == 0
    def ready():
        try:
            with urllib.request.urlopen("http://127.0.0.1:8001/api/version", timeout=1) as response:
                return response.status == 200 and "backend_version" in json.load(response)
        except (OSError, ValueError, TypeError):
            return False
    def stop(process):
        if not process:
            return
        try:
            os.killpg(process.pid, signal.SIGTERM)
            for _ in range(50):
                process.poll()
                os.killpg(process.pid, 0)
                time.sleep(.1)
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        process.wait()
    def interrupt(*args):
        raise SystemExit(130)
    signal.signal(signal.SIGTERM, interrupt)
    signal.signal(signal.SIGINT, interrupt)
    subprocess.run(["just", "build"], check=True)
    backend = client = None
    try:
        args = ["dx", "serve", "--platform", mode]
        if mode == "web":
            if occupied(8085):
                raise SystemExit("Port 8085 occupied")
            args += ["--port", "8085", "--no-default-features", "--features", "web"]
        if occupied(8001):
            if not ready():
                raise SystemExit("Port 8001 occupied without a healthy /api/version")
            print("Reusing existing backend", flush=True)
        else:
            backend_log = Path("target/opossum_backend.log")
            print(f"Backend logs: {backend_log}", flush=True)
            with backend_log.open("ab") as log:
                backend = subprocess.Popen(
                    ["./target/debug/opossum_backend"],
                    stdout=log,
                    stderr=subprocess.STDOUT,
                    start_new_session=True,
                )
            for _ in range(100):
                if backend.poll() is not None:
                    raise SystemExit(f"Backend exited during startup. See {backend_log}")
                if ready():
                    break
                time.sleep(.1)
            else:
                raise SystemExit(f"Backend readiness timeout. See {backend_log}")
        client = subprocess.Popen(args, cwd="opossum_gui", start_new_session=True)
        while client.poll() is None:
            if backend and backend.poll() is not None:
                raise SystemExit(f"Backend stopped. See {backend_log}")
            time.sleep(.2)
        raise SystemExit(client.returncode)
    finally:
        try:
            stop(client)
        finally:
            stop(backend)

# Build both development sidecars
[group('Build and clean')]
build:
    cargo build --locked --target-dir target -p opossum_cli -p opossum_backend

# Build optimized CLI and backend
[group('Build and clean')]
release:
    cargo build --locked --release -p opossum_cli -p opossum_backend

# Run an .opm file without a GUI and write reports to target/reports/
[group('Launch OPOSSUM')]
cli file:
    mkdir -p target/reports
    cargo run -p opossum_cli -- --file-path {{quote(file)}} --report-directory target/reports --show-logo false

# Generate model documents
[group('Examples and handbook')]
examples:
    cargo xtask examples

# Run workspace tests
[group('Verification')]
test:
    cargo test --workspace

# Run optical core tests
[group('Verification')]
test-core:
    cargo test -p opossum_core

# Exercise fixed detector alignment
[group('Verification')]
test-alignment:
    cargo test -p opossum_optimization --test alignment_test

# Format Rust sources
[group('Verification')]
fmt:
    cargo fmt --all

# Run Clippy across targets
[group('Verification')]
lint:
    cargo clippy --workspace --all-targets

# Check style and tests
[group('Verification')]
check:
    cargo fmt --all -- --check
    just lint
    just test

# Run the workspace CI task
[group('Verification')]
ci:
    cargo xtask ci

# Collect coverage using grcov
[group('Verification')]
coverage:
    cargo xtask coverage

# Serve the handbook using mdBook
[group('Examples and handbook')]
docs:
    cd doc/book && mdbook serve

# Remove Cargo artifacts
[group('Build and clean')]
clean:
    cargo clean
