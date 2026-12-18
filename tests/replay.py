"""V1 interoperability, torn writes, corrupt records and live writer tests."""
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from generated import scenario
from reference import Reference

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/release/exchange"


def fingerprint(data):
    h = 0xcbf29ce484222325
    for b in data:
        h = ((h ^ b) * 0x100000001b3) & (2**64 - 1)
    return f"{h:016x}"


def seal(body):
    return body + b" " + fingerprint(body).encode() + b"\n"


def cli(*args, data=b"", ok=True):
    p = subprocess.run([BIN, *args], input=data, capture_output=True, timeout=60)
    if (p.returncode == 0) != ok:
        raise AssertionError((args, p.returncode, p.stderr))
    return p


def campaign():
    # Independent encoder checks Rust replay against Python's private list state.
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "python.log"
        for seed in range(100):
            header = b"EXCHANGE/1 matching\n"
            prior = fingerprint(header)
            model = Reference()
            expected = []
            with path.open("wb") as f:
                f.write(header)
                for i, line in enumerate(scenario(seed), 1):
                    report = model.submit(line).encode()
                    expected.append(report)
                    ordered = sorted(model.live, key=lambda o: (o.side, o.price, o.id))
                    state = f"seq={i};" + "".join(
                        f"{o.side[0]},{o.price},{o.id},{o.owner},{o.remaining};" for o in ordered)
                    digest = fingerprint(state.encode())
                    body = f"V1 {i} {prior} {digest} {line.encode().hex()} {report.hex()}".encode()
                    prior = fingerprint(body)
                    f.write(body + b" " + prior.encode() + b"\n")
            replay = cli("--replay", path)
            summary = f"records=1000 state={digest} chain={prior}\n".encode()
            if replay.stdout != b"".join(expected) or replay.stderr != summary:
                raise AssertionError(f"replay diverged at seed {seed}")
    print("PASS 100 independent Python journals, 100000 requests and state fingerprints")


class Recovery(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.path = Path(directory.name) / "session"

    def test_phase3_funded_compatibility(self):
        replay = cli("--replay", ROOT / "tests/phase3-v1.log")
        self.assertEqual(replay.stderr, b"records=10 state=fd246fbee25aaf94 chain=801b8f9f7daf2059\n")
        data = (ROOT / "examples/funded.txt").read_bytes()
        self.assertEqual(replay.stdout, cli("--funded", data=data).stdout)

    def test_funded_restart_and_continue(self):
        data = (ROOT / "examples/funded.txt").read_bytes()
        first, last = data.split(b"CANCEL", 1)
        path = self.path
        a = cli("--funded", "--record", path, data=first)
        before = path.read_bytes()
        b = cli("--resume", path, data=b"CANCEL" + last)
        self.assertTrue(path.read_bytes().startswith(before))
        replay = cli("--replay", path)
        self.assertEqual(replay.stdout, a.stdout + b.stdout)
        self.assertEqual(replay.stdout, cli("--funded", data=data).stdout)
        self.assertEqual(replay.stderr, b.stderr)
        cli("--record", path, ok=False)

    def test_torn_last_write(self):
        path = self.path
        first = b"LIMIT 1 SELL 2 100\n"
        second = b"MARKET 2 BUY 2 1000\n"
        cli("--record", path, data=first + second)
        header, a, b = path.read_bytes().splitlines(keepends=True)
        for cut in (1, 3, 25, len(b)//2, len(b)-2, len(b)-1):
            partial = header + a + b[:cut]
            path.write_bytes(partial)
            cli("--replay", path, ok=False)
            self.assertEqual(path.read_bytes(), partial)
            restored = cli("--resume", path, data=second)
            self.assertIn(b"Discarding", restored.stderr)
            self.assertEqual(path.read_bytes(), header + a + b)
            self.assertEqual(cli("--replay", path).stdout, cli(data=first + second).stdout)

    def test_corrupt_or_unsupported_never_repaired(self):
        path = self.path
        cli("--record", path, data=b"LIMIT 1 BUY 1 1\nCANCEL 1 1\n")
        h, a, b = path.read_bytes().splitlines(keepends=True)
        fields = a.split()
        for bad in (b"", h[:-1], h.replace(b"/1", b"/2"), h+b, h+a+a, h+a+b.replace(b"V1", b"V2"),
                    h+a+b[:-4]+b"xxx\n", h+a[:-1]+b):
            path.write_bytes(bad)
            cli("--resume", path, ok=False)
            self.assertEqual(path.read_bytes(), bad)
        # Recompute the frame checksum to exercise semantic validation separately.
        for field in (0, 3, 5):
            changed = fields[:-1]
            changed[field] = b"00"
            path.write_bytes(h + seal(b" ".join(changed)))
            cli("--replay", path, ok=False)
            cli("--resume", path, ok=False)

    def test_crash_after_ack_and_exclusive_writer(self):
        path = self.path
        with subprocess.Popen([BIN, "--funded", "--record", path],
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE) as p:
            try:
                p.stdin.write(b"CREATE 1 1000 0 0\nSTART\nLIMIT 1 BUY 2 100\n")
                p.stdin.flush()
                self.assertEqual([p.stdout.readline() for _ in range(6)][-1], b"ASKS -\n")
                cli("--resume", path, ok=False)
            finally:
                p.kill()
        result = cli("--resume", path, data=b"ACCOUNT 1\nCANCEL 1 1\nACCOUNT 1\n")
        self.assertIn(b"cash=0 held_cash=1000", result.stdout)
        self.assertIn(b"cash=1000 held_cash=0", result.stdout)


if __name__ == "__main__":
    if sys.argv[1:] == ["--campaign"]:
        campaign()
    else:
        unittest.main(verbosity=2)
