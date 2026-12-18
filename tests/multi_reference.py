"""Independent linear books, one cash pool and reverse acquisition-cost accounting."""
import re
from collections import Counter

from funded_reference import Wallet, unsigned
from reference import Cancel, MAX_FIELD, MAX_ID, Reference, number, parse

TICKS = {"ALPHA": 5, "BETA": 10, "GAMMA": 1}


def display(number):
    return "NA" if number is None else str(number)


class MultiReference:
    def __init__(self):
        self.books = {s: Reference(tick) for s, tick in TICKS.items()}
        self.history = {s: [] for s in TICKS}
        self.cash = {}
        self.positions = {}
        self.seq = 0
        self.started = False

    def create(self, fields):
        if len(fields) < 3 or len(fields) % 3:
            raise ValueError("Syntax")
        owner = number(fields[1], MAX_ID)
        cash = unsigned(fields[2], 2**128 - 1)
        opening = {}
        for i in range(3, len(fields), 3):
            s = fields[i]
            if s not in TICKS:
                raise ValueError("UnknownInstrument")
            if s in opening:
                raise ValueError("Syntax")
            opening[s] = unsigned(fields[i+1], MAX_ID), unsigned(fields[i+2], MAX_FIELD)
        if self.started:
            raise ValueError("AlreadyStarted")
        if owner in self.cash:
            raise ValueError("DuplicateAccount")
        if sum(self.cash.values()) + cash > 2**126:
            raise ValueError("ArithmeticOverflow")
        positions = {}
        for s, tick in TICKS.items():
            n, basis = opening.get(s, (0, 0))
            if n + sum(p[s].units for p in self.positions.values()) > MAX_ID:
                raise ValueError("ArithmeticOverflow")
            if bool(n) != bool(basis):
                raise ValueError("InvalidBasis")
            # Wallet.cash here tracks only the signed net cash flow of this symbol.
            positions[s] = Wallet(0, n, n * basis * tick, [(n, basis * tick)])
        self.cash[owner] = cash
        self.positions[owner] = positions
        return "Created\n"

    def holds(self):
        cash, units = Counter(), Counter()
        for s, book in self.books.items():
            for order in book.live:
                if order.side == "BUY":
                    cash[order.owner] += order.price * TICKS[s] * order.remaining
                else:
                    units[order.owner, s] += order.remaining
        return cash, units

    def account(self, owner, holds):
        if owner not in self.cash:
            raise ValueError("UnknownAccount")
        cash, units = holds
        realized = 0
        gain = 0
        equity = self.cash[owner]
        rows = []
        for s, tick in TICKS.items():
            pos = self.positions[owner][s]
            locked = units[owner, s]
            cost = pos.open_cost()
            pnl = pos.cash + cost - pos.opening_value
            realized += pnl
            mark = self.history[s][-1][-1] if self.history[s] else None
            if pos.units and mark is None:
                value = unrealized = gain = equity = None
            else:
                value = pos.units * (mark or 0) * tick
                unrealized = value - cost
                if gain is not None:
                    gain += unrealized
                    equity += value
            rows.append(f"{s} units={pos.units-locked} held_units={locked} cost={cost} "
                        f"realized={pnl} mark_ticks={display(mark)} unrealized={display(unrealized)} "
                        f"value={display(value)}\n")
        return (f"T{owner} cash={self.cash[owner]-cash[owner]} held_cash={cash[owner]} "
                f"realized={realized} unrealized={display(gain)} equity={display(equity)}\n"
                + "".join(rows))

    def depth(self, symbol):
        b = self.books[symbol]
        return f"BIDS {b.depth('BUY')}\nASKS {b.depth('SELL')}\n"

    def trade(self, fields):
        self.seq += 1
        s = fields[1] if len(fields) > 1 else ""
        if s not in self.books:
            why = "UnknownInstrument" if len(fields) > 1 else "Syntax"
            return f"? #{self.seq}\nRejected({why})\n"
        book = self.books[s]
        line = " ".join(fields[:1] + fields[2:])
        try:
            request = parse(self.seq, line)
            if not self.started:
                raise ValueError("NotStarted")
            owner = request.owner
            if owner not in self.cash:
                raise ValueError("UnknownAccount")
            locked, reserved = self.holds()
            if not isinstance(request, Cancel):
                if request.side == "BUY":
                    need = request.budget or request.price * TICKS[s] * request.remaining
                    if need + locked[owner] > self.cash[owner]:
                        raise ValueError("InsufficientFunds")
                elif request.remaining + reserved[owner, s] > self.positions[owner][s].units:
                    raise ValueError("InsufficientInventory")
        except ValueError as error:
            return f"{s} #{self.seq}\nRejected({error})\n" + self.depth(s)

        owners = {o.id: o.owner for o in book.live}
        book.sequence = self.seq - 1
        report = book.submit(line).replace("SIM #", f"{s} #", 1)
        for row in report.splitlines():
            if not row.startswith("TRADE "):
                continue
            maker, taker, size, price = map(int, re.findall(r"\d+", row))
            self.history[s].append((maker, taker, size, price))
            buyer, seller = owner, owners[maker]
            if request.side == "SELL":
                buyer, seller = seller, buyer
            self.positions[buyer][s].purchases.append((size, price * TICKS[s]))
            for trader, delta in ((buyer, size), (seller, -size)):
                pos = self.positions[trader][s]
                pos.units += delta
                pos.cash -= delta * price * TICKS[s]
                self.cash[trader] -= delta * price * TICKS[s]
        return report

    def submit(self, line):
        f = line.split()
        if not f:
            return ""
        op = f[0]
        try:
            if op == "CREATE":
                return self.create(f)
            if f == ["START"]:
                if self.started:
                    raise ValueError("AlreadyStarted")
                self.started = True
                return "Started\n"
            if f == ["INSTRUMENTS"]:
                return "".join(f"{s} synthetic tick_paise={t} units_per_lot=1 currency=SIM_INR\n"
                               for s, t in TICKS.items())
            if f == ["PORTFOLIO"]:
                holds = self.holds()
                return "".join(self.account(i, holds) for i in sorted(self.cash)) + "EndPortfolio\n"
            if op == "ACCOUNT" and len(f) == 2:
                return self.account(number(f[1], MAX_ID), self.holds())
            if op in ("BOOK", "HISTORY") and len(f) == 2:
                s = f[1]
                if s not in self.books:
                    raise ValueError("UnknownInstrument")
                if op == "BOOK":
                    return self.depth(s)
                return "".join(f"{s} maker={m} taker={t} lots={n} ticks={p}\n"
                               for m, t, n, p in self.history[s]) + "EndHistory\n"
            if op in ("BOOK", "HISTORY", "INSTRUMENTS", "START", "ACCOUNT", "PORTFOLIO"):
                raise ValueError("Syntax")
        except ValueError as error:
            return f"Rejected({error})\n"
        return self.trade(f)
