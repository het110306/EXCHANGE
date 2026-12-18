"""One serial HTTP/1.1 connection. The feed trial reads each update before the ACK."""
import csv
import json
from pathlib import Path
import sys
import tempfile
from time import perf_counter_ns

from client import Server, Stream


def trial(repeat, directory, mode, n):
    args = ["--durable", Path(directory) / f"{repeat}.log"] if mode == "durable" else ["--memory"]
    s = Server(*args)
    client = s.connect()
    feed = None
    try:
        if mode == "feed":
            feed = Stream(s.port, s.tokens[0])
            if feed.receive()["sequence"] != "0":
                raise AssertionError("bad snapshot")
        headers = [{"Content-Type": "application/json", "Authorization": "Bearer " + token}
                   for token in s.tokens]
        inputs = []
        for i in range(-100, n):
            order = dict(request_id=f"bench{i}", symbol="ALPHA", lots="1")
            if i % 2 == 0:
                order.update(kind="limit", side="sell", ticks="2000")
            else:
                order.update(kind="market_buy", budget_paise="10000")
            inputs.append((json.dumps(order).encode(), headers[(1, 0, 0, 1)[i % 4]]))
        samples = []
        for i, (body, auth) in enumerate(inputs, -100):
            if i == 0:
                start = perf_counter_ns()
            t = perf_counter_ns()
            client.request("POST", "/v1/orders", body, auth)
            if feed:
                update = feed.receive()
                visible = perf_counter_ns() - t
                if update["type"] != "update" or int(update["sequence"]) != i + 101:
                    raise AssertionError(update)
            response = client.getresponse()
            data = response.read()
            elapsed = perf_counter_ns() - t
            result = json.loads(data)
            if (response.status != 200 or result["status"] != ("filled" if i % 2 else "rested")
                    or int(result["sequence"]) != i + 101):
                raise AssertionError(result)
            if i >= 0:
                samples.append(visible if feed else elapsed)
        duration = perf_counter_ns() - start
        samples.sort()
        return [mode, repeat, n, round(n * 1e9 / duration),
                *(samples[(n * pct + 99) // 100 - 1] for pct in (50, 95, 99, 100))]
    finally:
        if feed:
            feed.close()
        client.close()
        s.close()


if __name__ == "__main__":
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow("mode,trial,orders,per_second,p50_ns,p95_ns,p99_ns,max_ns".split(","))
    with tempfile.TemporaryDirectory() as directory:
        for mode in ('memory', 'feed', 'durable'):
            for repeat in range(1, 6):
                writer.writerow(trial(repeat, directory, mode, 1000 if mode == 'durable' else 10000))
                sys.stdout.flush()
