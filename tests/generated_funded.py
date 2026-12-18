"""Run 100 funded scenarios. CREATE/START and inspection lines are excluded from the count."""

import argparse
from collections import Counter
import hashlib
import random

from funded_reference import FundedReference
from generated import scenario
from verify_funded import Audit, ROOT, execute


def opening(seed):
    rng = random.Random(seed + 100000)
    accounts = {}
    for trader in range(1, 17):
        cash = rng.randint(100000, 2500000)
        units = rng.randint(10, 250)
        if trader == 1:
            cash = 0
        elif trader == 2:
            units = 0
        elif seed % 5 == 4 and trader >= 12:
            # Fund some maximum-width trades and leave other traders constrained.
            cash, units = 10**23, 2**34
        basis = rng.randint(1950, 2050) if units else 0
        accounts[trader] = cash, units, basis
    return accounts


def setup(accounts):
    return [f"CREATE {t} {c} {n} {p}" for t, (c, n, p) in accounts.items()] + ["START"]


def inputs(accounts, commands):
    lines = setup(accounts) + ["PORTFOLIO"]
    for command in commands:
        lines.extend((command, "PORTFOLIO"))
    return lines


def run(seed, accounts, commands, counts):
    lines = inputs(accounts, commands)
    # Only opening allocations determine the conservation baseline.
    baseline = {t: (cash, n, cash + 5 * n * p) for t, (cash, n, p) in accounts.items()}
    model = FundedReference()
    audit = Audit()
    initial = "".join(model.submit(line) for line in setup(accounts))
    snapshot = model.portfolio()
    previous = ["BIDS -", "ASKS -"] + snapshot.splitlines()
    prefix = initial + snapshot

    outputs = {}
    for profile in ("debug", "release"):
        output = execute(profile, lines)
        audit.assertTrue(output.startswith(prefix))
        blocks = output[len(prefix):].split("SIM #")
        audit.assertEqual(blocks[0], "")
        audit.assertEqual(len(blocks), len(commands) + 1)
        outputs[profile] = blocks

    for seq, command in enumerate(commands, 1):
        try:
            report = model.submit(command)
            expected = report + model.portfolio()
            for profile, blocks in outputs.items():
                actual = "SIM #" + blocks[seq]
                audit.assertEqual(actual, expected, profile)
            # The two transcripts agree byte for byte. Audit the shared Rust output.
            previous = audit.inspect(actual, baseline, previous)
            counts["trades"] += report.count("TRADE ")
            outcome = report.splitlines()[-3]
            counts[outcome.split("(")[0]] += 1
            if outcome.startswith("Rejected"):
                counts[outcome] += 1
            if outcome.startswith("Expired"):
                counts[outcome.split(", ")[1][:-1]] += 1
        except Exception:
            path = ROOT / "target" / f"funded-failure-{seed}.txt"
            path.write_text("\n".join(inputs(accounts, commands[:seq])) + "\n")
            print(f"Seed {seed} failed at trading request {seq}. Replay {path} with --funded")
            raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=int)
    parser.add_argument("--emit", action="store_true")
    args = parser.parse_args()
    if args.emit and args.seed is None:
        parser.error("--emit requires --seed")
    seeds = [args.seed] if args.seed is not None else range(1000, 1100)
    counts = Counter()
    digest = hashlib.sha256()
    for seed in seeds:
        accounts = opening(seed)
        commands = list(scenario(seed))
        if len(commands) != 1000 or commands != list(scenario(seed)) or opening(seed) != accounts:
            raise AssertionError("unreproducible scenario")
        if args.emit:
            print(*inputs(accounts, commands), sep="\n")
            return
        digest.update(("\n".join(inputs(accounts, commands)) + "\n").encode())
        run(seed, accounts, commands, counts)
    print(f"PASS {len(seeds)} funded sessions, {1000 * len(seeds)} trading commands per profile")
    print("Input SHA-256", digest.hexdigest())
    print(dict(sorted(counts.items())))


if __name__ == "__main__":
    main()
