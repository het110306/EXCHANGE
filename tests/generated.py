"""Seeded Phase 1D differential campaign. Run after both Cargo test profiles."""

import argparse
from collections import Counter
import hashlib
import random
import subprocess

from reference import MAX_FIELD, MAX_ID, Reference
from verify import Comparison, ROOT


def scenario(seed):
    """Use submission history only. Neither matcher influences the inputs."""
    rng = random.Random(seed)
    mode = seed % 5
    history = []
    for seq in range(1, 1001):
        trader = rng.randint(1, 4 if mode == 1 else 16)
        side = rng.choice(("BUY", "SELL"))
        size = rng.randint(1, 20)
        draw = rng.randrange(100)
        if draw < 5:
            yield rng.choice((
                "LIMIT 2 BUY 0 1", "MARKET 1 BUY 1 0", "CANCEL 1 -1",
                "MARKET 1 SELL 1 1", f"LIMIT {MAX_ID + 1} BUY 2 100",
                f"MARKET 3 BUY 1 {2**128}", f"LIMIT 4 SELL {MAX_FIELD + 1} 100",
                "CANCEL 3", "LIMIT 3 SELL 1 2.5",
            ))
        elif draw < 25 and history:
            target, owner = rng.choice(history[-25:])
            if rng.randrange(5) == 0:
                owner += 100
            yield f"CANCEL {owner} {target}"
        elif draw < (70 if mode == 3 else 48):
            if mode == 2:
                size *= 4
            if side == "BUY":
                cost = 10000 * size
                budget = rng.choice((1, cost - 1, cost, cost + 1, 2**128 - 1,
                                     rng.randint(1, 2 * cost)))
                yield f"MARKET {trader} BUY {size} {budget}"
            else:
                yield f"MARKET {trader} SELL {size}"
        else:
            if mode == 1:  # Tight price queues and repeated ownership.
                price = 1999 if side == "BUY" else 2000
            elif mode == 2:  # Deep sweeps across many levels.
                distance = rng.randint(1, 60)
                price = 2000 + (distance if side == "SELL" else -distance)
            elif mode == 4:  # Boundary-heavy integer inputs.
                price = rng.choice((1, 2, 2000, MAX_FIELD - 1, MAX_FIELD))
                size = rng.choice((1, size, MAX_FIELD))
            else:  # Balanced or thin markets.
                price = rng.randint(1995, 2005)
            history.append((seq, trader))
            yield f"LIMIT {trader} {side} {size} {price}"


def encode(commands):
    return ("\n".join(commands) + "\n").encode()


def verify(seed, commands, counts):
    data = encode(commands)
    model = Reference()
    audit = Comparison()
    reports = []
    stage = "reference"
    try:
        for seq, command in enumerate(commands, 1):
            report = model.submit(command)
            reports.append(report.encode())
            outcome = report.splitlines()[-3]
            counts["trades"] += report.count("TRADE ")
            counts[outcome.split("(")[0]] += 1
            if outcome.startswith("Expired"):
                counts[outcome.split(", ")[1][:-1]] += 1

        # Compare at each command boundary, even if a later command repairs state.
        for profile in ("debug", "release"):
            for run in (1, 2):
                stage = f"{profile} run {run}"
                binary = ROOT / "target" / profile / "exchange"
                result = subprocess.run([binary], input=data, capture_output=True)
                start = 0
                for seq, expected in enumerate(reports, 1):
                    end = start + len(expected)
                    if result.stdout[start:end] != expected:
                        raise AssertionError(
                            f"expected {expected!r}, got {result.stdout[start:end]!r}, "
                            f"stderr {result.stderr!r}")
                    start = end
                result.check_returncode()
                if start != len(result.stdout):
                    raise AssertionError("unexpected trailing output")

        # Four outputs were byte-identical. Audit their shared transcript once.
        stage = "invariants"
        audit.check_book(commands, result.stdout.decode())
    except Exception:
        if stage == "invariants":
            seq = getattr(audit, "audit_sequence", len(commands))
        path = ROOT / "target" / f"failure-{seed}.txt"
        path.write_bytes(encode(commands[:seq]))
        print(f"First failure in {stage}, seed {seed}, command {seq}. Replay {path}")
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int, help="run a single scenario")
    parser.add_argument("--emit", action="store_true", help="print one seed's CLI input")
    args = parser.parse_args()
    if args.emit:
        if args.seed is None:
            parser.error("--emit requires --seed")
        print(*scenario(args.seed), sep="\n")
        return
    seeds = range(100) if args.seed is None else [args.seed]
    counts = Counter()
    digest = hashlib.sha256()
    for seed in seeds:
        commands = list(scenario(seed))
        if len(commands) != 1000 or commands != list(scenario(seed)):
            raise AssertionError(f"seed {seed} did not reproduce 1000 commands")
        digest.update(encode(commands))
        verify(seed, commands, counts)
    print(f"PASS {len(seeds)} scenarios, {len(seeds) * 1000} commands, two runs per profile")
    print("Input SHA-256", digest.hexdigest())
    print(dict(sorted(counts.items())))


if __name__ == "__main__":
    main()
