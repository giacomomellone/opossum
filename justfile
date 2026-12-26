default:
    @just --list

# Check dependencies without installing anything
doctor:
    #!/usr/bin/env bash
    failed=0
    for tool in cargo rustc rustup python3 dx dot; do
        command -v "$tool" || { echo "Missing $tool (install Rust, Python, Graphviz and run just setup-gui)"; failed=1; }
    done
    rustup target list --installed | grep -qx wasm32-unknown-unknown || { echo "Run just setup-gui for web support"; failed=1; }
    exit "$failed"

# Install missing Dioxus and WebAssembly tooling
setup-gui:
    command -v dx || cargo install dioxus-cli --version 0.7.10 --locked
    rustup target add wasm32-unknown-unknown

# Launch desktop with a managed backend
gui: (_launch "desktop")

# Launch web on localhost port 8085
web: (_launch "web")

# The backend listens on 0.0.0.0:8001. Use a trusted network.
backend: build
    ./target/debug/opossum_backend

# Launch just the desktop client
frontend:
    cd opossum_gui && dx serve --platform desktop

_launch mode:
    #!/usr/bin/env python3
    import json, os, signal, socket, subprocess, shutil, time, urllib.request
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
            print("Reusing existing backend")
        else:
            backend = subprocess.Popen(["./target/debug/opossum_backend"], start_new_session=True)
            for _ in range(100):
                if backend.poll() is not None:
                    raise SystemExit("Backend exited during startup")
                if ready():
                    break
                time.sleep(.1)
            else:
                raise SystemExit("Backend readiness timeout")
        client = subprocess.Popen(args, cwd="opossum_gui", start_new_session=True)
        while client.poll() is None:
            if backend and backend.poll() is not None:
                raise SystemExit("Backend stopped")
            time.sleep(.2)
        raise SystemExit(client.returncode)
    finally:
        try:
            stop(client)
        finally:
            stop(backend)

# Build both development sidecars
build:
    cargo build --locked --target-dir target -p opossum_cli -p opossum_backend

# Build optimized CLI and backend
release:
    cargo build --locked --release -p opossum_cli -p opossum_backend

# Analyze an existing .opm document
cli file:
    mkdir -p target/reports
    cargo run -p opossum_cli -- --file-path {{quote(file)}} --report-directory target/reports --show-logo false

# Generate model documents
examples:
    cargo xtask examples

# Run workspace tests
test:
    cargo test --workspace

# Run optical core tests
test-core:
    cargo test -p opossum_core

# Exercise fixed detector alignment
test-alignment:
    cargo test -p opossum_optimization --test alignment_test

# Format Rust sources
fmt:
    cargo fmt --all

# Run Clippy across targets
lint:
    cargo clippy --workspace --all-targets

# Check style and tests
check:
    cargo fmt --all -- --check
    just lint
    just test

# Run the workspace CI task
ci:
    cargo xtask ci

# Collect coverage using grcov
coverage:
    cargo xtask coverage

# Serve the handbook using mdBook
docs:
    cd doc/book && mdbook serve

# Remove Cargo artifacts
clean:
    cargo clean
