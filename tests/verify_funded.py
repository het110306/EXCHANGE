"""Fixed financial tests and a separate audit of Rust's printed state."""

from collections import Counter
from pathlib import Path
import re
import subprocess
import unittest

from funded_reference import FundedReference

ROOT = Path(__file__).resolve().parents[1]


def execute(profile, lines):
    process = subprocess.run([ROOT / "target" / profile / "exchange", "--funded"],
                             input="\n".join(lines) + "\n", text=True,
                             capture_output=True, check=True)
    return process.stdout


class Audit(unittest.TestCase):
    def inspect(self, block, baseline, previous):
        """Reconstruct obligations from the printed Rust book, not oracle objects."""
        rows = block.splitlines()
        outcome = next(i for i, row in enumerate(rows) if row.startswith("BIDS ")) - 1
        bids, asks = rows[outcome + 1:outcome + 3]
        snapshots = rows[outcome + 3:]
        self.assertEqual(snapshots[-1], "EndPortfolio")
        if rows[outcome].startswith("Rejected"):
            self.assertEqual(outcome, 1)
            self.assertEqual(rows[outcome + 1:], previous)
        held_cash, held_units = Counter(), Counter()
        for side in (bids, asks):
            for price, queue in re.findall(r"(\d+)\[([^\]]+)\]", side):
                for owner, lots in re.findall(r"T(\d+)x(\d+)", queue):
                    if side == bids:
                        held_cash[int(owner)] += 5 * int(price) * int(lots)
                    else:
                        held_units[int(owner)] += int(lots)
        cash = units = 0
        seen = set()
        for row in snapshots[:-1]:
            name, *fields = row.split()
            trader = int(name[1:])
            self.assertNotIn(trader, seen)
            seen.add(trader)
            info = dict(field.split("=") for field in fields)
            free, locked, inventory, reserved = (int(info[k]) for k in
                                                ("cash", "held_cash", "units", "held_units"))
            self.assertGreaterEqual(min(free, locked, inventory, reserved), 0)
            self.assertEqual((locked, reserved), (held_cash[trader], held_units[trader]))
            cash += free + locked
            units += inventory + reserved
            if info["equity"] != "NA":
                pnl = int(info["realized"]) + int(info["unrealized"])
                self.assertEqual(int(info["equity"]), baseline[trader][2] + pnl)
        self.assertEqual(seen, set(baseline))
        self.assertTrue(set(held_cash).union(held_units) <= seen)
        self.assertEqual(cash, sum(a[0] for a in baseline.values()))
        self.assertEqual(units, sum(a[1] for a in baseline.values()))
        return rows[outcome + 1:]


class Fixed(unittest.TestCase):
    def compare(self, lines):
        model = FundedReference()
        expected = "".join(model.submit(line) for line in lines)
        for profile in ("debug", "release"):
            self.assertEqual(execute(profile, lines), expected)
        return expected

    def test_demo(self):
        lines = (ROOT / "examples/funded.txt").read_text().splitlines()
        output = self.compare(lines)
        self.assertIn("T1 cash=500 held_cash=10000 units=1 held_units=0 cost=9500", output)
        self.assertIn("cost=20000 realized=0 mark_ticks=2100 unrealized=1000 equity=21000", output)
        self.assertIn("cost=0 realized=2000 mark_ticks=2100 unrealized=0 equity=20000", output)

    def test_controls_and_sealing(self):
        output = self.compare([
            "CREATE 0 1 0 0", "CREATE 1 -1 0 0", "CREATE 1 1 1 0",
            "LIMIT 1 SELL 1 100", "CREATE 1 0 2 100", "CREATE 1 4 0 0",
            "ACCOUNT 1", "ACCOUNT 9", "START", "START", "CREATE 9 999 0 0",
            "ACCOUNT 1 extra", "PORTFOLIO extra", "MARKET 9 SELL 1", "PORTFOLIO",
        ])
        self.assertIn("SIM #2\nRejected(UnknownAccount)", output)
        self.assertIn("cost=1000 realized=0 mark_ticks=NA unrealized=NA equity=NA", output)

    def test_independent_holds_survive_rejects_and_self_expiry(self):
        output = self.compare([
            "CREATE 1 3000 3 100", "CREATE 2 0 1 100", "START",
            "LIMIT 1 BUY 1 99", "LIMIT 2 SELL 1 100", "LIMIT 1 SELL 2 101",
            "CANCEL 2 1", "MARKET 1 BUY 3 3000", "MARKET 1 SELL 2",
            "MARKET 1 BUY 3 2000", "ACCOUNT 1", "CANCEL 1 1", "CANCEL 1 3", "PORTFOLIO",
        ])
        self.assertIn("Rejected(NotOwner)", output)
        self.assertIn("Rejected(InsufficientFunds)", output)
        self.assertIn("Rejected(InsufficientInventory)", output)
        self.assertIn("Expired(2, SelfTrade)", output)
        self.assertIn("T1 cash=2005 held_cash=495 units=2 held_units=2", output)
        self.assertIn("T1 cash=2500 held_cash=0 units=4 held_units=0", output)

    def test_maximum_fields(self):
        self.compare([
            f"CREATE 1 {2**128} 0 0", f"CREATE 1 {2**126} 0 0",
            f"CREATE 2 {2**128 - 1} 0 0", f"CREATE 2 0 {2**64 - 1} 1",
            "CREATE 3 0 1 1", "START", "LIMIT 2 SELL 4294967295 4294967295",
            "MARKET 1 BUY 4294967295 92233720325598085124", "PORTFOLIO",
            "CANCEL 2 1", "PORTFOLIO",
        ])

    def test_fifo_loss_and_repricing(self):
        output = self.compare([
            "CREATE 1 1000 1 80", "CREATE 2 0 2 110", "CREATE 3 2000 0 0", "START",
            "LIMIT 2 SELL 2 100", "MARKET 1 BUY 4 1000", "LIMIT 3 BUY 2 95",
            "MARKET 1 SELL 3", "PORTFOLIO",
        ])
        self.assertIn("cost=500 realized=50 mark_ticks=95 unrealized=-25 equity=1425", output)


if __name__ == "__main__":
    unittest.main(verbosity=2)
