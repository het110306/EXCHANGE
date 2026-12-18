"""Exercise the release server over real loopback connections."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import os
import socket
import subprocess
import tempfile
import threading
import unittest

from client import BIN, LiveFeed, Server, Stream


def limit(key, side="buy", lots="1", ticks="2000", symbol="ALPHA"):
    return dict(request_id=key, kind="limit", symbol=symbol, side=side, lots=lots, ticks=ticks)


def cancel(key, target="1"):
    return dict(request_id=key, symbol="ALPHA", order_id=target)


def race(count, fn):
    ready = threading.Barrier(count, timeout=10)

    def send(i):
        ready.wait()
        return fn(i)

    with ThreadPoolExecutor(count) as workers:
        return list(workers.map(send, range(count)))


class Gateway(unittest.TestCase):
    def start(self, *args):
        self.s = Server(*args)
        self.addCleanup(self.s.close)
        self.api = self.s.request

    def stream(self, trader=1):
        ws = Stream(self.s.port, self.s.tokens[trader - 1])
        self.addCleanup(ws.close)
        return ws

    def test_concurrent_submissions_and_cross_book_risk(self):
        self.start()
        bids = [limit("a", ticks="15000"), limit("b", ticks="7500", symbol="BETA")]
        # 75,000 + 75,000 exceeds the shared 100,000 paise.
        def submit(i):
            return self.api("orders", bids[i], status=(200, 422))

        first, second = sorted(race(2, submit), key=lambda d: int(d["sequence"]))
        self.assertEqual((first["sequence"], first["status"]), ("1", "rested"))
        self.assertEqual((second["sequence"], second["error"]["code"]), ("2", "InsufficientFunds"))
        account = self.api("account")["account"]
        self.assertEqual((account["available_paise"], account["held_paise"]), ("25000", "75000"))
        self.assertEqual(len(account["orders"]), 1)
        results = race(16, lambda i: self.api("orders", limit(f"small{i}", ticks="1")))
        self.assertEqual(sorted(int(r["sequence"]) for r in results), list(range(3, 19)))

    def test_concurrent_idempotency_and_owner(self):
        self.start()
        results = race(12, lambda i: self.api("orders", limit("same")))
        self.assertTrue(all(r == results[0] for r in results))
        self.assertEqual(self.api("health")["duplicates"], "11")
        self.api("orders", limit("same", lots="2"), status=409)
        wrong = self.api("cancellations", cancel("same"), 2, 422)
        self.assertEqual(wrong["error"]["code"], "NotOwner")
        self.assertEqual(self.api("account", trader=2)["account"]["orders"], [])
        result = self.api("cancellations", cancel("c"))
        self.assertEqual(result["status"], "cancelled")
        self.assertEqual(result, self.api("cancellations", cancel("c")))
        self.assertEqual(self.api("account")["account"]["held_paise"], "0")
        self.assertEqual(self.api("snapshot")["sequence"], "3")

    def test_private_feed_and_rejection_sequence(self):
        self.start()
        invalid = Stream(self.s.port, "wrong")
        self.addCleanup(invalid.close)
        self.assertEqual(invalid.receive(), {"error": {"code": "Unauthorized"}})
        feed = self.stream()
        snap = feed.receive()
        reject = self.api("orders", limit("private-id", lots="11"), status=422)
        self.assertEqual(reject, self.api("orders", limit("private-id", lots="11"), status=422))
        update = feed.receive()
        self.assertEqual(update, dict(type="update", sequence="1", market=None,
                                     account=snap["account"], portfolio=snap["portfolio"]))
        self.api("orders", limit("other-user", side="sell"), 2)
        update = feed.receive()
        self.assertEqual(update["sequence"], "2")
        self.assertEqual(update["account"], snap["account"])
        self.assertNotIn("other-user", json.dumps(update))
        instruments = self.api("instruments")["instruments"]
        self.assertEqual([s["tick_paise"] for s in instruments], ["5", "10", "1"])

    def test_wire_and_account_validation(self):
        self.start()
        self.api("orders", limit("a"), trader=0, status=401)
        self.api("portfolio", trader=0, status=401)
        self.api("books/UNKNOWN", status=404)
        self.api("trades/ALPHA?limit=999999", status=400)
        bad = [b"{", b"[]", dict(limit("a"), trader="2"), limit(""), limit("a", ticks=5),
               limit("a", lots="01"), limit("a", ticks="0"), limit("a", lots="4294967296"),
               limit("a", side="bid"), limit("a", lots="1.0"), limit("a", ticks="-1"),
               limit("a", symbol="SIM"), dict(limit("a"), budget_paise="99"),
               dict(request_id="a", kind="market_buy", symbol="BETA", lots="1"),
               b'{"kind":"limit","kind":"market_buy"}']
        for payload in bad:
            self.assertIn("error", self.api("orders", payload, status=400))
        self.api("orders", b" " * 9000, status=413)
        self.api("cancellations", cancel("bad", "0"), status=400)
        self.api("cancellations", b'["cancel","ALPHA","1"]', status=400)
        self.api("cancellations", b'{"order_id":"1","order_id":"2","symbol":"ALPHA","request_id":"dup"}', status=400)
        self.assertEqual(self.api("snapshot")["sequence"], "0")
        buy = dict(kind="market_buy", request_id="a", symbol="ALPHA", lots="1")
        self.api("orders", dict(buy, budget_paise=str(2**128)), status=400)
        large = self.api("orders", dict(buy, budget_paise=str(2**128-1)), status=422)
        self.assertEqual(large["error"]["code"], "InsufficientFunds")
        short = self.api("orders", limit("s", "sell"), status=422)
        self.assertEqual(short["error"]["code"], "InsufficientInventory")
        self.assertEqual(self.api("books/ALPHA")["book"]["asks"], [])
        self.assertEqual(self.api("account")["sequence"], "2")

    def test_stream_and_reconstruction(self):
        self.start()
        buyer, seller = self.stream(), self.stream(2)
        for i, ws in enumerate([buyer, seller], 1):
            snap = ws.receive()
            self.assertEqual(snap, self.api("snapshot", trader=i))
            self.assertEqual(snap["sequence"], "0")
        self.api("orders", limit("ask", "sell", "3"), 2)
        for i, ws in enumerate([buyer, seller], 1):
            event = ws.receive()
            self.assertEqual(event["sequence"], "1")
            self.assertEqual(event["account"], self.api("account", trader=i)["account"])
            self.assertEqual(len(event["account"]["orders"]), i-1)
        buy = dict(kind="market_buy", request_id="buy", symbol="ALPHA", lots="3",
                   budget_paise="20000")
        receipt = self.api("orders", buy)
        self.assertEqual(receipt["status"], "expired_budget")
        for i, ws in enumerate([buyer, seller], 1):
            event = ws.receive()
            self.assertEqual((event["type"], event["sequence"]), ("update", "2"))
            self.assertEqual(event["market"]["trades"], receipt["trades"])
            self.assertEqual(event["market"]["stats"]["volume_lots"], "2")
            self.assertEqual(event["portfolio"], self.api("portfolio", trader=i)["portfolio"])
        self.assertEqual(self.api("trades/ALPHA")["trades"], receipt["trades"])
        self.assertEqual(self.api("trades/ALPHA?offset=1")["trades"], [])
        self.api("cancellations", cancel("remove"), 2)
        self.assertEqual(buyer.receive()["market"]["changes"],
                         [dict(side="sell", ticks="2000", lots="0")])
        self.assertEqual(self.api("books/ALPHA")["book"]["asks"], [])

    def test_disconnect_and_skipped_update(self):
        self.start()
        feed = self.stream()
        seq = int(feed.receive()["sequence"])
        self.api("orders", limit("a"))
        self.api("orders", limit("b", ticks="1999"))
        feed.receive()  # intentionally lose the first delta
        after_gap = feed.receive()
        self.assertNotEqual(int(after_gap["sequence"]), seq + 1)
        feed.close()
        self.api("orders", limit("c", ticks="1999"))
        fresh = self.stream()
        snapshot = fresh.receive()
        self.assertEqual(snapshot, self.api("snapshot"))
        book = snapshot["books"][0]
        depth = {l["ticks"]: l["lots"] for l in book["bids"]}
        for i in range(1, 4):
            self.api("cancellations", cancel(f"c{i}", str(i)))
            delta = fresh.receive()
            self.assertEqual(delta["sequence"], str(i + 3))
            for c in delta["market"]["changes"]:
                if c["lots"] == "0":
                    del depth[c["ticks"]]
                else:
                    depth[c["ticks"]] = c["lots"]
            actual = self.api("books/ALPHA")["book"]["bids"]
            self.assertEqual(depth, {l["ticks"]: l["lots"] for l in actual})

    def test_example_client_automatically_replaces_stale_view(self):
        self.start()
        live = LiveFeed(self.s.port, self.s.tokens[0])
        self.addCleanup(live.close)
        self.assertEqual(live.receive()["sequence"], "0")
        self.api("orders", limit("one"))
        live.stream.receive()  # lose sequence 1 without updating the cursor
        self.api("orders", limit("two"))
        self.assertEqual(live.receive(), self.api("snapshot"))
        live.stream.sock.shutdown(socket.SHUT_RDWR)
        self.api("orders", limit("three"))
        self.assertEqual(live.receive(), self.api("snapshot"))
        self.api("orders", limit("four"))
        self.assertEqual(live.receive()["type"], "update")
        self.assertEqual(live.sequence, 4)

    def test_durable_retry_after_lost_ack_and_torn_tail(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "session.log"
            self.start("--durable", path)
            feed = self.stream()
            feed.receive()
            payload = limit("unread")
            conn = self.s.connect()
            conn.request("POST", "/v1/orders", json.dumps(payload), {
                "Authorization": "Bearer " + self.s.tokens[0], "Content-Type": "application/json"})
            self.assertEqual(feed.receive()["sequence"], "1")
            conn.close()  # no HTTP response read
            self.s.close()
            self.start("--resume", path)
            receipt = self.api("orders", payload)
            self.assertEqual(receipt["sequence"], "1")
            self.api("orders", limit("unread", ticks="1"), status=409)
            denied = self.api("orders", limit("bad", lots="20"), status=422)
            fill = dict(kind="market_sell", symbol="ALPHA", lots="1", request_id="sell")
            trade = self.api("orders", fill, 2)
            self.assertEqual(trade["status"], "filled")
            snapshot = self.api("snapshot")
            self.s.close()
            good = path.read_bytes()
            self.assertNotIn(self.s.tokens[0].encode(), good)
            path.write_bytes(good + b"V1 4 torn")
            self.start("--resume", path)
            self.assertEqual(self.api("orders", payload), receipt)
            self.assertEqual(self.api("orders", fill, 2), trade)
            self.assertEqual(self.api("orders", limit("bad", lots="20"), status=422), denied)
            self.assertEqual(self.api("snapshot"), snapshot)
            self.assertEqual(path.read_bytes(), good)
            self.assertEqual(self.api("orders", limit("next"))["sequence"], "4")
            self.s.close()
            corrupt = path.read_bytes()[:-2] + b"Z\n"
            path.write_bytes(corrupt)
            env = dict(os.environ, EXCHANGE_TOKEN_1=self.s.tokens[0], EXCHANGE_TOKEN_2=self.s.tokens[1])
            run = subprocess.run([BIN, "--resume", path, "--port", "0"], capture_output=True,
                                 env=env, timeout=5)
            self.assertNotEqual(run.returncode, 0)
            self.assertIn(b"checksum", run.stderr)
            self.assertEqual(path.read_bytes(), corrupt)


if __name__ == "__main__":
    unittest.main(verbosity=2)
