"""Run after cargo test --offline and cargo test --offline --release."""

from collections import Counter
from pathlib import Path
import re
import subprocess
import unittest

from reference import Cancel, MAX_ID, Reference, parse

ROOT = Path(__file__).resolve().parents[1]


def transcripts(filename="cases.txt"):
    for block in Path(__file__).with_name(filename).read_text().strip().split("\n\n"):
        name, *lines = block.splitlines()
        inputs = [line[1:] for line in lines if line.startswith(">")]
        expected = "".join(line + "\n" for line in lines if not line.startswith(">"))
        yield name, inputs, expected


class Comparison(unittest.TestCase):
    maxDiff = None

    def run_trace(self, inputs, expected=None):
        model = Reference()
        reports = [model.submit(line) for line in inputs]
        reference = "".join(reports)
        if expected is not None:
            self.assertEqual(reference, expected)
        data = ("\n".join(inputs) + "\n").encode()
        for profile in ("debug", "release"):
            binary = ROOT / "target" / profile / "exchange"
            def run():
                return subprocess.run([binary], input=data, capture_output=True,
                                      check=True).stdout

            output = run()
            self.assertEqual(output, run(), f"{profile} repeat differs")
            self.assertEqual(output.decode(), reference, profile)
            self.check_book(inputs, output.decode())
        return reports

    def check_book(self, inputs, output):
        """Audit the Rust transcript independently of the model's live list."""
        orders, filled, expired = {}, Counter(), Counter()
        previous = ["BIDS -", "ASKS -"]
        cancelled = Counter()
        live = {}
        commands = [line for line in inputs if line.strip()]
        blocks = output.split("SIM #")[1:]
        self.assertEqual(len(commands), len(blocks))
        for seq, (command, block) in enumerate(zip(commands, blocks), 1):
            self.audit_sequence = seq
            header, *trades, outcome, bids, asks = block.splitlines()
            self.assertEqual(int(header), seq)
            if outcome.startswith("Rejected"):
                self.assertEqual(trades, [])
                self.assertEqual([bids, asks], previous)
                try:
                    request = parse(seq, command)
                except ValueError as error:
                    self.assertEqual(outcome, f"Rejected({error})")
                else:
                    self.assertIsInstance(request, Cancel)
                    if request.target in live:
                        self.assertNotEqual(orders[request.target].owner, request.owner)
                        self.assertEqual(outcome, "Rejected(NotOwner)")
                    else:
                        self.assertEqual(outcome, "Rejected(UnknownOrder)")
            elif outcome.startswith("Cancelled"):
                self.assertEqual(trades, [])
                request = parse(seq, command)
                target, size = map(int, re.findall(r"\d+", outcome))
                self.assertEqual(request.target, target)
                self.assertEqual(request.owner, orders[target].owner)
                self.assertEqual(live[target], size)
                cancelled[target] += size
            else:
                orders[seq] = parse(seq, command)
                # The previous snapshot was checked for best-price/FIFO order.
                # Its opposite side is the only legal sequence of makers.
                queue = [oid for oid in live if orders[oid].side != orders[seq].side]
                if outcome.startswith("Expired"):
                    expired[seq] = int(outcome.split("(")[1].split(",")[0])
            previous = [bids, asks]

            spent = 0
            for index, trade in enumerate(trades):
                maker, taker, size, price = map(int, re.findall(r"\d+", trade))
                self.assertEqual(taker, seq)
                self.assertEqual(maker, queue[index])
                cap = min(live[maker], orders[taker].remaining - filled[taker])
                if orders[taker].budget is not None:
                    cap = min(cap, (orders[taker].budget - spent) // (5 * price))
                self.assertEqual(size, cap)
                self.assertLess(maker, taker)
                self.assertGreater(size, 0)
                self.assertNotEqual(orders[maker].owner, orders[taker].owner)
                self.assertNotEqual(orders[maker].side, orders[taker].side)
                self.assertEqual(price, orders[maker].price)
                if orders[taker].budget is not None:
                    spent += 5 * price * size
                    self.assertLessEqual(spent, orders[taker].budget)
                if orders[taker].price is None:
                    self.assertNotIn("Rested", outcome)
                elif orders[taker].side == "BUY":
                    self.assertLessEqual(price, orders[taker].price)
                else:
                    self.assertGreaterEqual(price, orders[taker].price)
                filled[maker] += size
                filled[taker] += size

            if seq in orders:
                taker_order = orders[seq]
                left = taker_order.remaining - filled[seq]
                if not left:
                    self.assertEqual(outcome, "Filled")
                else:
                    # Only a budget-limited fill can leave both parties unfinished.
                    next_index = len(trades)
                    if trades and size < live[maker]:
                        next_index -= 1
                    head = orders[queue[next_index]] if next_index < len(queue) else None
                    if taker_order.price is not None:
                        limit = taker_order.price
                        crosses = head and (head.price <= limit if taker_order.side == "BUY"
                                            else head.price >= limit)
                        if crosses:
                            self.assertEqual(head.owner, taker_order.owner)
                            self.assertEqual(outcome, f"Expired({left}, SelfTrade)")
                        else:
                            self.assertEqual(outcome, f"Rested({left})")
                    elif head is None:
                        self.assertEqual(outcome, f"Expired({left}, NoLiquidity)")
                    elif head.owner == taker_order.owner:
                        self.assertEqual(outcome, f"Expired({left}, SelfTrade)")
                    else:
                        self.assertIsNotNone(taker_order.budget)
                        self.assertLess(taker_order.budget - spent, 5 * head.price)
                        self.assertEqual(outcome, f"Expired({left}, Budget)")

            live = {}
            best = {}
            for side, row in (("BUY", bids), ("SELL", asks)):
                prices = []
                for level in row.split()[1:]:
                    if level == "-":
                        continue
                    price, queue = level[:-1].split("[")
                    prices.append(int(price))
                    last_id = 0
                    for entry in queue.split(","):
                        oid, owner, size = map(int, re.findall(r"\d+", entry))
                        self.assertGreater(oid, last_id)
                        self.assertNotIn(oid, live)
                        self.assertGreater(size, 0)
                        order = orders[oid]
                        self.assertIsNotNone(order.price)
                        self.assertEqual((order.side, order.price, order.owner),
                                         (side, int(price), owner))
                        live[oid] = size
                        last_id = oid
                self.assertEqual(prices, sorted(set(prices), reverse=side == "BUY"))
                if prices:
                    best[side] = prices[0]
            if len(best) == 2:
                self.assertLess(best["BUY"], best["SELL"])
            for oid, order in orders.items():
                self.assertEqual(order.remaining, filled[oid] + expired[oid] + cancelled[oid] + live.get(oid, 0))

    def test_a1_through_a12(self):
        cases = list(transcripts())
        self.assertEqual([case[0] for case in cases], [f"[A{i}]" for i in range(1, 13)])
        for name, inputs, expected in cases:
            with self.subTest(case=name):
                reports = self.run_trace(inputs, expected)
                if name == "[A11]":
                    sizes = re.findall(r"x(\d+)", reports[1])
                    self.assertEqual(sum(map(int, sizes)), 8_589_934_590)

    def test_cancellations(self):
        cases = list(transcripts("cancel.txt"))
        self.assertEqual([case[0] for case in cases], ["[B1]", "[B2]", "[B3]"])
        for name, inputs, expected in cases:
            with self.subTest(case=name):
                self.run_trace(inputs, expected)

    def test_markets(self):
        cases = list(transcripts("market.txt"))
        self.assertEqual([case[0] for case in cases], [f"[C{i}]" for i in range(1, 9)])
        for name, inputs, expected in cases:
            with self.subTest(case=name):
                self.run_trace(inputs, expected)

    def test_regressions(self):
        cases = list(transcripts("regression.txt"))
        self.assertEqual([case[0] for case in cases], ["[D1]", "[D2]"])
        for name, inputs, expected in cases:
            with self.subTest(case=name):
                self.run_trace(inputs, expected)

    def test_a13_sequence_exhaustion(self):
        # The paired Rust unit test seeds the same private state.
        model = Reference()
        model.sequence = MAX_ID - 1
        self.assertEqual(model.submit("LIMIT 1 BUY 1 99"),
                         f"SIM #{MAX_ID}\nRested(1)\nBIDS 99[#{MAX_ID}:T1x1]\nASKS -\n")
        with self.assertRaisesRegex(OverflowError, "SequenceExhausted"):
            model.submit("LIMIT 2 SELL 1 99")
        self.assertEqual(model.sequence, MAX_ID)
        self.assertEqual(model.live, [parse(MAX_ID, "LIMIT 1 BUY 1 99")])

    def test_rejections_preserve_both_sides_and_fifo(self):
        reports = self.run_trace([
            "LIMIT 1 BUY 3 99", "LIMIT 2 SELL 2 100", "LIMIT 3 SELL 1 100",
            "LIMIT 4 BUY 5 100 extra", "LIMIT 4 BUY +2 100",
            "LIMIT 4 BUY 1 4294967296", "LIMIT 4 BUY 0 100",
            "  \t ", "LIMIT 0004 BUY 02 0100",
        ])
        self.assertEqual([r.splitlines()[1] for r in reports[3:7]], [
            "Rejected(Syntax)", "Rejected(InvalidInteger)",
            "Rejected(OutOfRange)", "Rejected(ZeroValue)",
        ])
        self.assertIn("TRADE maker=2 taker=8 lots=2 ticks=100", reports[-1])
        self.assertTrue(reports[-1].endswith("BIDS 99[#1:T1x3]\nASKS 100[#3:T3x1]\n"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
