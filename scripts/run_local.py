#!/usr/bin/env python3
"""
RFOE — Local development launcher.

One-command script that brings up the entire RFOE stack on your local machine:

    python scripts/run_local.py

What it does:
  1. Checks required tools are installed (cargo, node, npm, psql, redis-cli, brew).
  2. Starts Postgres + Redis via Homebrew (idempotent).
  3. Creates the `rfoe` database if it doesn't exist.
  4. Builds the Rust API (`cargo build -p rfoe-api`).
  5. Starts the Axum REST + tonic gRPC server on :8080 / :50051.
  6. Starts the Vite + React frontend on :5173.
  7. Prints the local URLs and waits until you press Ctrl+C.

The only manual step: paste a free Mapbox token into the in-app TokenBanner
(or set VITE_MAPBOX_TOKEN in frontend/.env) so the map tiles load.

Press Ctrl+C at any time to stop all services and clean up.
"""

from __future__ import annotations

import os
import signal
import subprocess
import sys
import time
from pathlib import Path
from typing import List, Optional

# ---------------------------------------------------------------------------
# Constants / paths
# ---------------------------------------------------------------------------

REPO_ROOT = Path(__file__).resolve().parent.parent
FRONTEND_DIR = REPO_ROOT / "frontend"
API_BIN = REPO_ROOT / "target" / "debug" / "rfoe-api"

API_PORT = 8080
GRPC_PORT = 50051
FRONTEND_PORT = 5173

DATABASE_URL = "postgres://rfoe:rfoe@localhost:5432/rfoe"
REDIS_URL = "redis://localhost:6379"

HEALTH_URL = f"http://localhost:{API_PORT}/healthz"

# Colored terminal output helpers
GREEN = "\033[92m"
YELLOW = "\033[93m"
RED = "\033[91m"
BOLD = "\033[1m"
RESET = "\033[0m"


def log(msg: str, color: str = "") -> None:
    print(f"{color}{msg}{RESET}", flush=True)


def step(msg: str) -> None:
    log(f"[==] {msg}", BOLD)


def ok(msg: str) -> None:
    log(f"[ok] {msg}", GREEN)


def warn(msg: str) -> None:
    log(f"[!] {msg}", YELLOW)


def err(msg: str) -> None:
    log(f"[x] {msg}", RED)


# ---------------------------------------------------------------------------
# Process management
# ---------------------------------------------------------------------------

class ProcessHandle:
    """Tracks a background subprocess so we can terminate it on exit."""

    def __init__(self, name: str, proc: subprocess.Popen):
        self.name = name
        self.proc = proc

    def terminate(self) -> None:
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()


_processes: List[ProcessHandle] = []


def cleanup(signum=None, frame=None) -> None:
    """Stop all child processes and exit."""
    log("\n", "")
    step("Shutting down services…")
    for handle in reversed(_processes):
        handle.terminate()
        ok(f"stopped {handle.name}")
    log("Goodbye.", BOLD)
    sys.exit(0)


signal.signal(signal.SIGINT, cleanup)
signal.signal(signal.SIGTERM, cleanup)


def run_bg(name: str, cmd: List[str], cwd: Optional[Path] = None,
           env: Optional[dict] = None) -> ProcessHandle:
    """Start a background process and register it for cleanup."""
    full_env = dict(os.environ)
    if env:
        full_env.update(env)
    log(f"starting {name}…", YELLOW)
    proc = subprocess.Popen(cmd, cwd=str(cwd) if cwd else None, env=full_env,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            text=True)
    handle = ProcessHandle(name, proc)
    _processes.append(handle)
    return handle


# ---------------------------------------------------------------------------
# Pre-flight checks
# ---------------------------------------------------------------------------

def require_tool(name: str, cmd: List[str], install_hint: str) -> None:
    """Verify a CLI tool is available; abort with a helpful message if not."""
    try:
        subprocess.run(cmd, capture_output=True, check=False, timeout=10)
    except (FileNotFoundError, subprocess.TimeoutExpired, OSError):
        err(f"{name} not found.")
        log(f"   Install hint: {install_hint}", RED)
        sys.exit(1)


def preflight() -> None:
    step("Pre-flight checks")
    checks = [
        ("cargo",   ["cargo", "--version"], "brew install rustup-init && rustup-init -y"),
        ("node",    ["node", "--version"],  "brew install node"),
        ("npm",     ["npm", "--version"],   "brew install node"),
        ("psql",    ["psql", "--version"],  "brew install postgresql@19"),
        ("redis-cli", ["redis-cli", "--version"], "brew install redis"),
        ("brew",    ["brew", "--version"],  "https://brew.sh/"),
    ]
    for name, cmd, hint in checks:
        try:
            result = subprocess.run(cmd, capture_output=True, text=True, timeout=10)
            if result.returncode != 0:
                raise FileNotFoundError(name)
            ok(f"{name} available ({result.stdout.strip().splitlines()[0]})")
        except (FileNotFoundError, subprocess.TimeoutExpired):
            err(f"{name} not found or not working.")
            log(f"   Install hint: {hint}", RED)
            sys.exit(1)


# ---------------------------------------------------------------------------
# Infra: Postgres + Redis
# ---------------------------------------------------------------------------

def start_infra() -> None:
    step("Starting Postgres + Redis (Homebrew services)")
    for service in ["postgresql@19", "redis"]:
        log(f"  brew services start {service}…", YELLOW)
        result = subprocess.run(["brew", "services", "start", service],
                                capture_output=True, text=True)
        if result.returncode != 0 and "already started" not in result.stdout:
            warn(f"brew services start {service} returned non-zero (may already be running): "
                 f"{result.stderr.strip() or result.stdout.strip()}")

    # Wait for ports to accept connections
    log("waiting for Postgres and Redis to accept connections…", YELLOW)
    for _ in range(30):
        pg_ok = subprocess.run(["pg_isready", "-h", "localhost", "-p", "5432"],
                               capture_output=True).returncode == 0
        redis_ok = subprocess.run(["redis-cli", "-h", "localhost", "-p", "6379", "ping"],
                                  capture_output=True).returncode == 0
        if pg_ok and redis_ok:
            ok("Postgres and Redis are accepting connections")
            return
        time.sleep(1)
    err("Postgres or Redis did not become ready in time.")
    sys.exit(1)


def ensure_database() -> None:
    step("Ensuring `rfoe` database exists")
    result = subprocess.run(
        ["psql", "-h", "localhost", "-U", "rfoe", "-d", "rfoe", "-c", "SELECT 1"],
        capture_output=True, text=True,
    )
    if result.returncode == 0:
        ok("database `rfoe` already exists")
        return
    log("  database missing; creating `rfoe`…", YELLOW)
    create = subprocess.run(["createdb", "-h", "localhost", "-U", "rfoe", "rfoe"],
                            capture_output=True, text=True)
    if create.returncode != 0:
        err(f"failed to create database: {create.stderr.strip() or create.stdout.strip()}")
        log("   Make sure Postgres is running and the `rfoe` role exists.", RED)
        sys.exit(1)
    ok("database `rfoe` created")


# ---------------------------------------------------------------------------
# API build + start
# ---------------------------------------------------------------------------

def build_api() -> None:
    step("Building Rust API (cargo build -p rfoe-api)")
    log("  this may take a minute on first run…", YELLOW)
    result = subprocess.run(["cargo", "build", "-p", "rfoe-api"],
                            cwd=str(REPO_ROOT),
                            capture_output=False)  # stream cargo output to terminal
    if result.returncode != 0:
        err("cargo build failed. See output above for errors.")
        sys.exit(1)
    ok("Rust API built successfully")


def start_api() -> ProcessHandle:
    step("Starting Axum REST + tonic gRPC server")
    handle = run_bg(
        "rfoe-api",
        [str(API_BIN)],
        cwd=REPO_ROOT,
        env={"DATABASE_URL": DATABASE_URL, "REDIS_URL": REDIS_URL},
    )

    log(f"waiting for API healthcheck at {HEALTH_URL}…", YELLOW)
    import urllib.request
    import urllib.error

    for _ in range(60):  # up to ~60 seconds
        if handle.proc.poll() is not None:
            err("API process exited unexpectedly.")
            sys.exit(1)
        try:
            with urllib.request.urlopen(HEALTH_URL, timeout=2) as resp:
                if resp.status == 200:
                    ok("API is healthy on :8080 (gRPC on :50051)")
                    return handle
        except (urllib.error.URLError, OSError):
            pass
        time.sleep(1)
    err("API did not become healthy in time.")
    sys.exit(1)


# ---------------------------------------------------------------------------
# Frontend start
# ---------------------------------------------------------------------------

def start_frontend() -> ProcessHandle:
    step("Starting Vite + React frontend")
    node_modules = FRONTEND_DIR / "node_modules"
    if not node_modules.exists():
        log("  node_modules missing; running npm install…", YELLOW)
        subprocess.run(["npm", "install"], cwd=str(FRONTEND_DIR), check=True)

    env = dict(os.environ)
    env["VITE_API_BASE"] = f"http://localhost:{API_PORT}"
    handle = run_bg("vite-frontend", ["npm", "run", "dev"],
                    cwd=FRONTEND_DIR, env=env)

    log("waiting for Vite dev server on :5173…", YELLOW)
    import urllib.request
    import urllib.error

    for _ in range(60):
        if handle.proc.poll() is not None:
            err("frontend process exited unexpectedly.")
            sys.exit(1)
        try:
            with urllib.request.urlopen(f"http://localhost:{FRONTEND_PORT}/",
                                        timeout=2) as resp:
                if resp.status == 200:
                    ok(f"frontend is running at http://localhost:{FRONTEND_PORT}")
                    return handle
        except (urllib.error.URLError, OSError):
            pass
        time.sleep(1)
    err("frontend did not become ready in time.")
    sys.exit(1)


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------

def main() -> None:
    print(f"{BOLD}=== RFOE — Local Development Launcher ==={RESET}\n")

    preflight()
    print()

    start_infra()
    print()

    ensure_database()
    print()

    build_api()
    print()

    start_api()
    print()

    start_frontend()
    print()

    # ------------------------------------------------------------------
    # Success banner
    # ------------------------------------------------------------------
    print(f"{BOLD}{GREEN}All services running!{RESET}\n")
    print(f"  Frontend (Mapbox visualizer):  {BOLD}http://localhost:{FRONTEND_PORT}{RESET}")
    print(f"  REST API + Swagger UI:         {BOLD}http://localhost:{API_PORT}/swagger-ui{RESET}")
    print(f"  OpenAPI spec:                  {BOLD}http://localhost:{API_PORT}/api-docs/openapi.json{RESET}")
    print(f"  gRPC endpoint:                 {BOLD}localhost:{GRPC_PORT}{RESET}\n")
    print(f"{YELLOW}Golden Path:{RESET} the Oslo → NYC route and fuel-intensity heatmap load "
          f"automatically with zero clicks.")
    print(f"{YELLOW}Manual step:{RESET} paste a free Mapbox token into the in-app TokenBanner "
          f"(or set VITE_MAPBOX_TOKEN in frontend/.env) so map tiles load.\n")
    print(f"Get a free token at: https://account.mapbox.com/access-tokens/\n")
    print(f"{BOLD}Press Ctrl+C to stop all services.{RESET}\n")

    # Keep the main process alive so background services keep running.
    try:
        while True:
            # Check that children are still alive
            for handle in _processes:
                if handle.proc.poll() is not None:
                    err(f"{handle.name} exited unexpectedly (code {handle.proc.returncode}).")
                    cleanup()
            time.sleep(2)
    except KeyboardInterrupt:
        cleanup()


if __name__ == "__main__":
    main()
