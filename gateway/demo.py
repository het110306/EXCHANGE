"""A complete loopback example. Each run owns a fresh in-memory server."""
from client import Server, LiveFeed


def main():
    server = Server()
    try:
        feed = LiveFeed(server.port, server.tokens[0])
        try:
            snapshot = feed.receive()
            print(f"Buyer snapshot #{snapshot['sequence']} on 127.0.0.1:{server.port}")
            ask = dict(request_id="ask", symbol="ALPHA", kind="limit",
                       side="sell", lots="3", ticks="2000")
            buy = dict(request_id="buy", symbol="ALPHA", kind="market_buy",
                       lots="3", budget_paise="20000")
            cancel = dict(request_id="withdraw", symbol="ALPHA", order_id="1")
            for trader, route, intent in [(2, "orders", ask), (1, "orders", buy),
                                          (2, "cancellations", cancel)]:
                ack = server.request(route, intent, trader)
                event = feed.receive()
                if ack["sequence"] != event["sequence"]:
                    raise RuntimeError("feed gap")
                print(f"#{event['sequence']} {ack['status']}, changes {event['market']['changes']}")
                print("  Buyer available paise", event["account"]["available_paise"])
                if intent == buy:
                    if server.request(route, intent, trader) != ack:
                        raise RuntimeError("retry diverged")
                    print("  Same buy retried, original receipt returned")
            print("ALPHA tape", server.request("trades/ALPHA")["trades"])
            print("Health", server.request("health"))
        finally:
            feed.close()
    finally:
        server.close()


if __name__ == "__main__":
    main()
