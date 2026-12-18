"""Live timer, authentication, manual interleaving and deterministic step checks."""
import time
import unittest
from client import Server

CONFIG = dict(seed=1977, counts=[3,1,1,2,1,2], parameters=[2,2,100,45,2,50],
              window=8, skew=3, max_lots=4, horizon=500, speed=50)


class Lab(unittest.TestCase):
    def new(self):
        server = Server("--lab")
        self.addCleanup(server.close)
        return server.request

    def test_timer_manual_and_stop(self):
        api = self.new()
        api("agents", trader=0, status=401)
        api("agents", dict(action="start", config=dict(CONFIG, counts=[100]*6)), status=409)
        api("agents", dict(action="start", config=CONFIG))
        deadline = time.monotonic()+5
        while api("agents")["step"] < 15:
            self.assertLess(time.monotonic(),deadline)
            time.sleep(.03)
        receipt = api("orders",dict(request_id="manual",kind="limit",symbol="ALPHA",
                                    side="buy",ticks="1",lots="1"))
        self.assertEqual(receipt["status"],"rested")
        api("agents",dict(action="pause"))
        paused = api("agents")
        time.sleep(.1)
        self.assertEqual(api("agents"),paused)
        api("agents",dict(action="step"))
        self.assertEqual(api("agents")["step"],paused["step"]+1)
        api("agents",dict(action="speed",speed=80))
        api("agents",dict(action="resume"))
        time.sleep(.2)
        api("agents",dict(action="stop"))
        end = api("agents")
        self.assertEqual(end["mode"],"Stopped")
        self.assertGreater(end["step"],paused["step"]+1)
        self.assertEqual(api("account")["account"]["orders"][0]["order_id"],receipt["sequence"])
        for a in end["agents"]:
            self.assertEqual((a["reserved"],a["held"]),("0",["0"]*3))
        api("agents",dict(action="resume"),status=409)

    def test_repeat(self):
        def run():
            api=self.new()
            api("agents",dict(action="prepare",config=CONFIG))
            for _ in range(100):
                api("agents",dict(action="step"))
            return api("agents"),api("snapshot")
        self.assertEqual(run(),run())

    def test_durable_compatibility_gate(self):
        server=Server("--memory")
        self.addCleanup(server.close)
        server.request("agents",dict(action="start",config=CONFIG),status=409)


if __name__=="__main__":
    unittest.main(verbosity=2)
