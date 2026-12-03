#!/usr/bin/env python3
"""Exercise scout list and trace over loopback HTTPS using a temporary CA."""

import argparse
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
from pathlib import Path
import ssl
import subprocess
import tempfile
import threading
import time


APP = {"id": 42, "name": "fixture-app"}
TRACE = {"id": 7, "name": "fixture-trace", "spans": []}
REQUESTS = [
    (["ls"], "/api/v0/apps", "apps", [APP]),
    (["trace", "42", "7", "--compact"], "/api/v0/apps/42/traces/7?compact=true", "trace", TRACE),
]


def create_context(directory):
    def openssl(*options):
        subprocess.run(["openssl", *options], cwd=directory, check=True, capture_output=True)

    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
            "-subj", "/CN=Scout Fixture CA", "-keyout", "ca.key", "-out", "ca.pem",
            "-addext", "basicConstraints=critical,CA:TRUE")
    openssl("req", "-new", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=localhost",
            "-keyout", "server.key", "-out", "server.csr")
    (directory / "extensions").write_text("subjectAltName=DNS:localhost\nextendedKeyUsage=serverAuth\n")
    openssl("x509", "-req", "-in", "server.csr", "-CA", "ca.pem", "-CAkey", "ca.key",
            "-CAcreateserial", "-out", "server.pem", "-days", "1", "-extfile", "extensions")
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.minimum_version = ssl.TLSVersion.TLSv1_2
    context.load_cert_chain(directory / "server.pem", directory / "server.key")
    return context


class Fixture(BaseHTTPRequestHandler):
    def do_GET(self):
        for _, path, key, payload in REQUESTS:
            if self.path == path and self.headers.get("X-SCOUT-API") == "fixture-only":
                self.server.negotiated.append(self.connection.version())
                body = json.dumps({"results": {key: payload}}).encode()
                self.send_response(200)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)
                return
        self.send_error(404)

    def log_message(self, *_):
        pass


def run_smoke(binaries, directory):
    fake_op = directory / "op"
    fake_op.write_text("#!/bin/sh\n[ \"$1\" = read ] && printf '%s\\n' fixture-only\n")
    fake_op.chmod(0o700)
    env = {
        "PATH": str(directory),
        "SCOUT_HOME": str(directory),
        "SCOUT_OP_ENTRY_PATH": "op://fixture/scout/api-key",
        "SCOUT_BENCH_CA": str(directory / "ca.pem"),
        "LC_ALL": "C",
    }
    context = create_context(directory)
    with HTTPServer(("127.0.0.1", 0), Fixture) as server:
        server.socket = context.wrap_socket(server.socket, server_side=True)
        server.negotiated = []
        worker = threading.Thread(target=server.serve_forever)
        worker.start()
        report = {}
        try:
            for label, path in binaries:
                binary = str(Path(path).resolve())
                port = server.server_port
                report[label] = []
                untrusted = {key: value for key, value in env.items() if key != "SCOUT_BENCH_CA"}
                commands = [
                    ("trusted", "localhost", env),
                    ("untrusted", "localhost", untrusted),
                    ("wrong-host", "127.0.0.1", env),
                ]
                for args, _, _, expected in REQUESTS:
                    for case, host, child_env in commands:
                        argv = [binary, *args, "--quiet", "--json", "--timeout", "3",
                                "--api-base", f"https://{host}:{port}/api/v0"]
                        requests_before = len(server.negotiated)
                        started = time.monotonic_ns()
                        result = subprocess.run(argv, env=child_env, capture_output=True, timeout=5)
                        wall_ms = (time.monotonic_ns() - started) / 1e6
                        if case == "trusted":
                            if result.returncode or json.loads(result.stdout) != expected:
                                raise RuntimeError(f"{label} {args}: {result.stderr.decode()}")
                            protocol = server.negotiated[requests_before]
                        else:
                            if result.returncode == 0 or len(server.negotiated) != requests_before:
                                raise RuntimeError(f"{label} {args}: accepted certificate in {case}")
                            protocol = None
                        report[label].append({
                            "command": args, "case": case, "exit": result.returncode,
                            "protocol": protocol, "wall_ms": wall_ms,
                        })
        finally:
            server.shutdown()
            worker.join()
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", metavar="LABEL=PATH", nargs="+",
                        type=lambda value: value.split("=", 1))
    options = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="scout-tls-smoke-") as workdir:
        print(json.dumps(run_smoke(options.binaries, Path(workdir)), indent=2))
