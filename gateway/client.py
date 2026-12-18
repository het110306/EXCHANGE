"""Small standard-library driver for local tests and measurements."""
import base64
import hashlib
import http.client
import json
import os
from pathlib import Path
import socket
import struct
import subprocess

ROOT = Path(__file__).resolve().parent
BIN = ROOT / "target/release/gateway"


class Server:
    def __init__(self, *args):
        self.tokens = [os.urandom(24).hex() for _ in range(2)]
        env = dict(os.environ, EXCHANGE_TOKEN_1=self.tokens[0], EXCHANGE_TOKEN_2=self.tokens[1])
        self.proc = subprocess.Popen([BIN, *(args or ["--memory"]), "--port", "0"],
                                     stdout=subprocess.PIPE, env=env)
        line = self.proc.stdout.readline()
        if not line.startswith(b"Listening on 127.0.0.1:"):
            self.close()
            raise RuntimeError(line)
        self.port = int(line.split(b":")[-1])

    def close(self):
        if self.proc.poll() is None:
            self.proc.kill()
        self.proc.wait(timeout=5)
        self.proc.stdout.close()

    def connect(self):
        return http.client.HTTPConnection("127.0.0.1", self.port, timeout=10)

    def request(self, route, payload=None, trader=1, status=200):
        client = self.connect()
        try:
            headers = {"Content-Type": "application/json"}
            if trader:
                headers["Authorization"] = "Bearer " + self.tokens[trader - 1]
            if isinstance(payload, dict):
                payload = json.dumps(payload)
            client.request("POST" if payload is not None else "GET",
                           "/v1/" + route, payload, headers)
            response = client.getresponse()
            data = json.loads(response.read())
            allowed = status if isinstance(status, tuple) else (status,)
            if response.status not in allowed:
                raise AssertionError((route, response.status, data))
            return data
        finally:
            client.close()


class Stream:
    """Read server text frames. Only our short masked authentication frame is sent."""
    def __init__(self, port, token):
        self.sock = socket.create_connection(("127.0.0.1", port), timeout=5)
        self.reader = self.sock.makefile("rb")
        key = base64.b64encode(os.urandom(16))
        self.sock.sendall(
            f"GET /v1/ws HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n".encode() +
            b"Connection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\n"
            b"Sec-WebSocket-Key: " + key + b"\r\n\r\n")
        response = self.reader.readline()
        if not response.startswith(b"HTTP/1.1 101 "):
            raise AssertionError(response)
        accept = http.client.parse_headers(self.reader).get("Sec-WebSocket-Accept")
        digest = hashlib.sha1(key + b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest()
        if base64.b64encode(digest).decode() != accept:
            raise AssertionError("bad upgrade")
        data = json.dumps({"token": token}).encode()
        mask = os.urandom(4)
        if len(data) >= 126:
            raise ValueError("test token too long")
        self.sock.sendall(bytes([129, 128 + len(data)]) + mask +
                          bytes(b ^ mask[i % 4] for i, b in enumerate(data)))

    def receive(self):
        def read_exact(size):
            data = self.reader.read(size)
            if len(data) != size:
                raise ConnectionError("incomplete WebSocket frame")
            return data

        head = read_exact(2)
        if head[0] == 136:
            raise ConnectionError("WebSocket closed")
        if head[0] != 129 or head[1] >= 128:
            raise AssertionError(("expected server text frame", head))
        size = head[1]
        if size == 126:
            size, = struct.unpack("!H", read_exact(2))
        elif size == 127:
            size, = struct.unpack("!Q", read_exact(8))
        return json.loads(read_exact(size))

    def close(self):
        self.reader.close()
        self.sock.close()


class LiveFeed:
    """Example cursor. On a gap or broken connection return a replacement snapshot.

    Try one reconnect per read. Surface a persistent outage to the caller instead
    of silently keeping an old view live. This is a local test driver only.
    """
    def __init__(self, port, token):
        self.port = port
        self.token = token
        self.stream = Stream(port, token)
        self.sequence = None

    def receive(self):
        for attempt in range(2):
            try:
                event = self.stream.receive()
                if "error" in event:
                    raise RuntimeError(event["error"])
                if event["type"] == "snapshot":
                    self.sequence = int(event["sequence"])
                    return event
                if (event["type"] == "update" and self.sequence is not None
                        and int(event["sequence"]) == self.sequence + 1):
                    self.sequence += 1
                    return event
            except OSError:
                if attempt:
                    raise
            self.close()
            self.sequence = None
            if attempt == 0:
                self.stream = Stream(self.port, self.token)
        raise RuntimeError("missing replacement snapshot")

    def close(self):
        self.stream.close()
