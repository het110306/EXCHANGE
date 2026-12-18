"""Cross-instrument differential tests and a separate conservation audit."""
import argparse
from collections import Counter
import hashlib
import random
import re
import subprocess
import tempfile
import unittest

from multi_reference import MultiReference, TICKS
from replay import cli, ROOT


def execute(profile, lines):
    p = subprocess.run([ROOT / "target" / profile / "exchange", "--multi"],
                       input="\n".join(lines) + "\n", text=True, capture_output=True, check=True)
    return p.stdout


def oracle(lines):
    model = MultiReference()
    return "".join(model.submit(line) for line in lines)


class Fixed(unittest.TestCase):
    def compare(self, lines):
        expected = oracle(lines)
        for profile in ("debug", "release"):
            self.assertEqual(execute(profile, lines), expected)
        return expected

    def test_demo(self):
        text = self.compare((ROOT / "examples/multi.txt").read_text().splitlines())
        self.assertIn("BETA #2\nRejected(InsufficientFunds)", text)
        self.assertIn("T2 cash=19900 held_cash=0 realized=2400 unrealized=3400 equity=49800", text)

    def test_setup_and_unknown_symbol(self):
        text = self.compare([
            "CREATE 2 100 ALPHA 1 1 ALPHA 1 1", "CREATE 2 100 DELTA 1 2",
            "CREATE 2 100 BETA 1 0", "CREATE 2 100 BETA 1 10", "CREATE 2 1", "START",
            "CREATE 3 1", "BOOK OTHER", "LIMIT OTHER 2 SELL 1 10", "ACCOUNT 2",
            "LIMIT BETA 2 SELL 1 5", "CANCEL ALPHA 2 2", "BOOK BETA", "CANCEL BETA 2 2",
            "PORTFOLIO", "HISTORY GAMMA",
        ])
        self.assertIn("BETA #2\nRested(1)", text)
        self.assertIn("unrealized=NA equity=NA", text)

    def test_multi_restart_including_history_and_held_assets(self):
        a = ["CREATE 1 2000", "CREATE 2 0 ALPHA 2 10 BETA 2 10", "START",
             "LIMIT ALPHA 1 BUY 2 100", "MARKET ALPHA 2 SELL 1", "LIMIT BETA 2 SELL 2 100"]
        b = ["MARKET BETA 1 BUY 1 1000", "CANCEL ALPHA 1 1", "HISTORY ALPHA",
             "HISTORY BETA", "PORTFOLIO"]
        data = lambda lines: ("\n".join(lines) + "\n").encode()
        with tempfile.TemporaryDirectory() as d:
            path = d + "/multi.log"
            first = cli("--multi", "--record", path, data=data(a))
            with open(path, "ab") as f:
                f.write(b"V1 7 unfinished")
            tail = cli("--resume", path, data=data(b))
            replay = cli("--replay", path)
            self.assertEqual(first.stdout + tail.stdout, replay.stdout)
            self.assertEqual(tail.stderr.splitlines()[-1], replay.stderr.strip())
            self.assertEqual(replay.stdout.decode(), self.compare(a + b))


def scenario(seed):
    rng = random.Random(seed)
    symbols = list(TICKS)
    opening = {}
    commands = []
    history = []
    for owner in range(1, 7):
        cash = rng.randint(30000, 300000)
        positions = {s: (rng.randint(1, 50), rng.randint(900, 1100)) for s in symbols}
        opening[owner] = cash, positions
    for seq in range(1, 1001):
        owner = rng.randint(1, 6)
        s = rng.choice(symbols)
        side = rng.choice(["BUY", "SELL"])
        lots = rng.randint(1, 8)
        ticks = rng.randint(997, 1003)
        draw = rng.randrange(100)
        if draw < 20 and history:
            target, symbol, trader = rng.choice(history[-24:])
            if rng.randrange(4):
                s = symbol
            if rng.randrange(4):
                owner = trader
            commands.append(f"CANCEL {s} {owner} {target}")
        elif draw < 43:
            cmd = f"MARKET {s} {owner} {side} {lots}"
            if side == "BUY":
                cmd += f" {lots * ticks * TICKS[s] + rng.choice([-1, 0, 1])}"
            commands.append(cmd)
        else:
            history.append((seq, s, owner))
            commands.append(f"LIMIT {s} {owner} {side} {lots} {ticks}")
    return opening, commands


def setup(opening):
    lines = []
    for owner, (cash, positions) in opening.items():
        holdings = " ".join(f"{s} {n} {p}" for s, (n, p) in positions.items())
        lines.append(f"CREATE {owner} {cash} {holdings}")
    return lines + ["START"]


INSPECT = [f"BOOK {s}" for s in TICKS] + ["PORTFOLIO"]
HISTORY = [f"HISTORY {s}" for s in TICKS]


def inputs(opening, commands):
    return setup(opening) + [line for cmd in commands for line in [cmd] + INSPECT] + HISTORY


def audit(check, snapshot, opening):
    """Only consume Rust's printed queues and portfolios and immutable opening totals."""
    rows = iter(snapshot.splitlines())
    holds, reserves = Counter(), Counter()
    ids = set()
    for s, tick in TICKS.items():
        for side in ("BIDS", "ASKS"):
            row = next(rows)
            check.assertTrue(row.startswith(side))
            for price, queue in re.findall(r"(\d+)\[([^\]]+)\]", row):
                for order, trader, lots in re.findall(r"#(\d+):T(\d+)x(\d+)", queue):
                    check.assertNotIn(order, ids)
                    ids.add(order)
                    if side == "BIDS":
                        holds[int(trader)] += int(lots) * int(price) * tick
                    else:
                        reserves[int(trader), s] += int(lots)
    total, inventory = 0, Counter()
    for trader, (cash, positions) in opening.items():
        row = next(rows).split()
        check.assertEqual(row[0], f"T{trader}")
        values = dict(x.split("=") for x in row[1:])
        free, held = int(values["cash"]), int(values["held_cash"])
        check.assertGreaterEqual(free, 0)
        check.assertEqual(held, holds[trader])
        total += free + held
        if values["equity"] != "NA":
            basis = sum(n * p * TICKS[s] for s, (n, p) in positions.items())
            check.assertEqual(int(values["equity"]), cash + basis +
                              int(values["realized"]) + int(values["unrealized"]))
        for s in TICKS:
            name, available, held, *_ = next(rows).split()
            check.assertEqual(name, s)
            available, held = int(available.split("=")[1]), int(held.split("=")[1])
            check.assertGreaterEqual(available, 0)
            check.assertEqual(held, reserves[trader, s])
            inventory[s] += available + held
    check.assertEqual(total, sum(v[0] for v in opening.values()))
    for s in TICKS:
        check.assertEqual(inventory[s], sum(v[1][s][0] for v in opening.values()))


def campaign(seeds):
    check = unittest.TestCase()
    digest = hashlib.sha256()
    counts = Counter()
    for seed in seeds:
        opening, commands = scenario(seed)
        check.assertEqual((opening, commands), scenario(seed))
        lines = inputs(opening, commands)
        digest.update(("\n".join(lines) + "\n").encode())
        model = MultiReference()
        prefix = "".join(model.submit(line) for line in setup(opening))
        streams = {}
        for profile in ("debug", "release"):
            output = execute(profile, lines)
            check.assertTrue(output.startswith(prefix))
            streams[profile] = output[len(prefix):].split("EndPortfolio\n")
            check.assertEqual(len(streams[profile]), len(commands) + 1)
        previous = "".join(model.submit(line) for line in INSPECT)
        for i, cmd in enumerate(commands):
            try:
                report = model.submit(cmd)
                snapshot = "".join(model.submit(line) for line in INSPECT)
                for profile, blocks in streams.items():
                    actual = blocks[i] + "EndPortfolio\n"
                    check.assertEqual(actual, report + snapshot, profile)
                audit(check, actual[len(report):], opening)
                if "Rejected(" in report:
                    check.assertEqual(previous, snapshot)
                previous = snapshot
                counts[cmd.split()[1]] += report.count("TRADE ")
                counts["cash_rejects"] += report.count("InsufficientFunds")
                counts["stock_rejects"] += report.count("InsufficientInventory")
            except Exception:
                path = ROOT / "target" / f"multi-failure-{seed}.txt"
                path.write_text("\n".join(inputs(opening, commands[:i+1])) + "\n")
                print(f"Failed seed {seed}, command {i+1}, replay {path}")
                raise
        history = "".join(model.submit(line) for line in HISTORY)
        for blocks in streams.values():
            check.assertEqual(blocks[-1], history)
    print(f"PASS {len(seeds)} multi sessions, {1000 * len(seeds)} requests per profile")
    print(digest.hexdigest(), counts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--campaign", action="store_true")
    parser.add_argument("--seed", type=int)
    parser.add_argument("--emit", action="store_true")
    args = parser.parse_args()
    if args.emit:
        if args.seed is None:
            parser.error("--emit requires --seed")
        print(*inputs(*scenario(args.seed)), sep="\n")
    elif args.seed is not None or args.campaign:
        campaign([args.seed] if args.seed is not None else range(2000, 2100))
    else:
        unittest.main(verbosity=2)
