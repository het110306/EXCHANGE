"""Sequential pipe round trips, including Python driver, parsing, output and optional storage."""
import csv
from pathlib import Path
import subprocess
import sys
import tempfile
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[1]
CYCLE = [b"LIMIT 1 SELL 1 2000\n", b"MARKET 2 BUY 1 10000\n",
         b"LIMIT 2 SELL 1 2000\n", b"MARKET 1 BUY 1 10000\n"]


def trial(mode, directory, repeat, n):
    args = [ROOT / "target/release/exchange"]
    if mode != "matching":
        args.append("--funded")
    if mode == "journal":
        args.extend(["--record", Path(directory) / f"{repeat}.log"])
    with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as p:
        def send(data):
            p.stdin.write(data)
            p.stdin.flush()

        if mode != "matching":
            send(b"CREATE 1 100000 1 2000\nCREATE 2 100000 0 0\nSTART\n")
            if p.stdout.read(len(b"Created\nCreated\nStarted\n")) != b"Created\nCreated\nStarted\n":
                raise RuntimeError("setup failed")

        samples = []
        for i in range(-200, n):
            if i == 0:
                start = perf_counter_ns()
            t = perf_counter_ns()
            send(CYCLE[i % 4])
            block = [p.stdout.readline() for _ in range(4 + i % 2)]
            elapsed = perf_counter_ns() - t
            if block[-3] != (b"Filled\n" if i % 2 else b"Rested(1)\n"):
                raise RuntimeError(block)
            if i >= 0:
                samples.append(elapsed)
        duration = perf_counter_ns() - start
        p.stdin.close()
        if p.wait():
            raise RuntimeError("CLI exited with error")
    samples.sort()
    return [mode, repeat, n, round(n * 1e9 / duration),
            *(samples[n * pct // 100 - 1] for pct in (50, 95, 99, 100))]


if __name__ == "__main__":
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("mode,trial,orders,per_second,p50_ns,p95_ns,p99_ns,max_ns".split(","))
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as directory:
        for mode in ("matching", "funded", "journal"):
            for repeat in range(1, 6):
                writer.writerow(trial(mode, directory, repeat, 2000 if mode == "journal" else 10000))
                sys.stdout.flush()
