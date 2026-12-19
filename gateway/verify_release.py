"""Opt-in release checks on temporary loopback servers. Requires >200 open files."""
import json
import socket
import tempfile
import unittest
from collections import Counter
from pathlib import Path

from client import Server, Stream
from verify import limit, race


class Release(unittest.TestCase):
    def test_experiment_cursor_races_and_token_isolation(self):
        server = Server("--lab")
        self.addCleanup(server.close)
        api = server.request
        design = dict(seed=1, counts=[15,5,5,10,5,10], scenario="Breaker", baseline=500,
                      shock=200, recovery=600, intensity=65, threshold=60, halt=50, skew=3)
        start = dict(id="pair",offset=0,design=design)
        api("experiment",start,trader=0,status=401)
        first = api("experiment",start)
        self.assertEqual(first,api("experiment",start,trader=2))
        self.assertEqual(api("experiment",start,status=409)["error"]["code"],"StaleRun")
        api("experiment",dict(start,reset=True),status=409)
        cursor = dict(id="pair",offset=100)
        replies = race(12,lambda _:api("experiment",cursor,status=(200,409,429)))
        winners = [r for r in replies if isinstance(r,list)]
        self.assertEqual(len(winners),1)
        self.assertEqual(winners[0],api("experiment",cursor,trader=2))
        refusals = Counter(r["error"]["code"] for r in replies if isinstance(r,dict))
        self.assertTrue(set(refusals)<= {"Busy","StaleRun"})
        print("Competing cursor refusals",dict(refusals))
        api("experiment",dict(cursor,id="other",reset=True),status=409)
        api("experiment",dict(cursor,reset=True))
        api("experiment",dict(cursor,offset=200),status=409)
        api("experiment",dict(cursor,offset=200),trader=2)
        self.assertEqual(api("snapshot")["sequence"],"0")

    def test_burst_admission_and_retry(self):
        # Preconnect before the burst. Durable sync keeps the writer occupied.
        with tempfile.TemporaryDirectory() as tmp:
            server = Server("--durable",Path(tmp)/"release.log")
            try:
                clients = []
                try:
                    for _ in range(192):
                        conn = server.connect()
                        conn.connect()
                        clients.append(conn)
                    orders = [limit(f"burst-{i}",ticks="1") for i in range(len(clients))]
                    for conn, order in zip(clients,orders):
                        conn.request("POST","/v1/orders",json.dumps(order),{
                            "Content-Type":"application/json","Authorization":"Bearer "+server.tokens[0]})
                    accepted, refused = [], []
                    for conn, order in zip(clients,orders):
                        response = conn.getresponse()
                        data = json.loads(response.read())
                        if response.status==429:
                            self.assertEqual(data["error"]["code"],"QueueFull")
                            refused.append(order)
                        else:
                            self.assertEqual(response.status,200)
                            accepted.append(int(data["sequence"]))
                finally:
                    for conn in clients:
                        conn.close()
                health = server.request("health")
                print("Burst accepted / refused",len(accepted),len(refused))
                self.assertEqual(int(health["queue_capacity"]),128)
                self.assertEqual(int(health["queue_full"]),len(refused))
                self.assertEqual(sorted(accepted),list(range(1,len(accepted)+1)))
                self.assertTrue(refused,"Queue did not saturate on this host")
                receipt = server.request("orders",refused[0])
                self.assertEqual(int(receipt["sequence"]),len(accepted)+1)
                self.assertEqual(receipt,server.request("orders",refused[0]))
                self.assertEqual(len(server.request("account")["account"]["orders"]),len(accepted)+1)
            finally:
                server.close()

    def test_slow_reader_resnapshot(self):
        server = Server("--memory")
        self.addCleanup(server.close)
        stream = Stream(server.port,server.tokens[0])
        self.addCleanup(stream.close)
        stream.sock.setsockopt(socket.SOL_SOCKET,socket.SO_RCVBUF,8192)
        self.assertEqual(stream.receive()["sequence"],"0")
        # Hold the reader while the private order projection fills the socket buffer.
        for i in range(420):
            server.request("orders",limit(f"lag-{i}",ticks="1"))
        for _ in range(421):
            if stream.receive()["type"]=="gap":
                break
        else:
            self.fail("Socket never stalled on this host")
        self.assertEqual(stream.receive(),server.request("snapshot"))
        self.assertGreaterEqual(int(server.request("health")["resyncs"]),1)
        server.request("orders",limit("next",ticks="1"))
        self.assertEqual(stream.receive()["sequence"],"421")


if __name__=="__main__":
    unittest.main(verbosity=2)
