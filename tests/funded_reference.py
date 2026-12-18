"""Independent financial overlay on the Phase 1 linear-scan matcher.

Keep total assets and derive holds by rescanning live orders. For FIFO cost,
price the *newest* unsold purchases backwards. Derive realized P&L from the
cash/cost identity rather than accumulating Rust's per-disposal gains.
"""

from dataclasses import dataclass
import re

from reference import Cancel, MAX_FIELD, MAX_ID, Reference, number, parse


def unsigned(token, maximum):
    if token and not token.strip("0"):
        return 0
    return number(token, maximum)


@dataclass
class Wallet:
    cash: int
    units: int
    opening_value: int
    purchases: list

    def open_cost(self):
        remaining = self.units
        cost = 0
        for quantity, price in reversed(self.purchases):
            if not remaining:
                break
            kept = min(quantity, remaining)
            cost += kept * price
            remaining -= kept
        if remaining:
            raise AssertionError("position exceeds acquisition history")
        return cost


class FundedReference(Reference):
    def __init__(self):
        super().__init__()
        self.accounts = {}
        self.baseline = None
        self.mark = None

    def totals(self):
        return (sum(a.cash for a in self.accounts.values()),
                sum(a.units for a in self.accounts.values()))

    def create(self, fields):
        if len(fields) != 5:
            raise ValueError("Syntax")
        trader = number(fields[1], MAX_ID)
        cash = unsigned(fields[2], 2**128 - 1)
        units = unsigned(fields[3], MAX_ID)
        basis = unsigned(fields[4], MAX_FIELD)
        if self.baseline is not None:
            raise ValueError("AlreadyStarted")
        if trader in self.accounts:
            raise ValueError("DuplicateAccount")
        old_cash, old_units = self.totals()
        if cash + old_cash > 2**126 or units + old_units > MAX_ID:
            raise ValueError("ArithmeticOverflow")
        if bool(basis) != bool(units):
            raise ValueError("InvalidBasis")
        self.accounts[trader] = Wallet(cash, units, cash + units * basis * 5,
                                       [(units, basis * 5)])
        return "Created\n"

    def holds(self):
        result = {owner: [0, 0] for owner in self.accounts}
        for order in self.live:
            if order.side == "BUY":
                result[order.owner][0] += 5 * order.price * order.remaining
            else:
                result[order.owner][1] += order.remaining
        return result

    def account_line(self, trader, holds):
        if trader not in self.accounts:
            raise ValueError("UnknownAccount")
        account = self.accounts[trader]
        locked, reserved = holds[trader]
        cash = account.cash - locked
        units = account.units - reserved
        if min(cash, units) < 0:
            raise AssertionError("negative available assets")
        cost = account.open_cost()
        realized = account.cash + cost - account.opening_value
        mark = self.mark if self.mark is not None else "NA"
        gain = equity = "NA"
        if self.mark is not None or account.units == 0:
            value = account.units * (self.mark or 0) * 5
            gain = value - cost
            equity = account.cash + value
        return (f"T{trader} cash={cash} held_cash={locked} units={units} "
                f"held_units={reserved} cost={cost} realized={realized} "
                f"mark_ticks={mark} unrealized={gain} equity={equity}\n")

    def portfolio(self):
        holds = self.holds()
        return "".join(self.account_line(i, holds) for i in sorted(self.accounts)) + "EndPortfolio\n"

    def authorize(self, request):
        if self.baseline is None:
            raise ValueError("NotStarted")
        if request.owner not in self.accounts:
            raise ValueError("UnknownAccount")
        if isinstance(request, Cancel):
            return
        held_cash, held_units = self.holds()[request.owner]
        account = self.accounts[request.owner]
        if request.side == "BUY":
            need = request.budget or request.remaining * request.price * 5
            if need + held_cash > account.cash:
                raise ValueError("InsufficientFunds")
        elif request.remaining + held_units > account.units:
            raise ValueError("InsufficientInventory")

    def trade(self, line):
        if self.sequence == MAX_ID:
            raise OverflowError("SequenceExhausted")
        try:
            request = parse(self.sequence + 1, line)
            self.authorize(request)
        except ValueError as error:
            self.sequence += 1
            return (f"SIM #{self.sequence}\nRejected({error})\n"
                    f"BIDS {self.depth('BUY')}\nASKS {self.depth('SELL')}\n")

        owners = {o.id: o.owner for o in self.live}
        report = super().submit(line)
        for maker, qty, price in re.findall(r"TRADE maker=(\d+) taker=\d+ lots=(\d+) ticks=(\d+)", report):
            buyer, seller = request.owner, owners[int(maker)]
            if request.side == "SELL":
                buyer, seller = seller, buyer
            self.mark = int(price)
            quantity = int(qty)
            value = quantity * self.mark * 5
            self.accounts[buyer].cash -= value
            self.accounts[seller].cash += value
            self.accounts[buyer].units += quantity
            self.accounts[seller].units -= quantity
            self.accounts[buyer].purchases.append((quantity, self.mark * 5))
        if self.totals() != self.baseline:
            raise AssertionError("reference failed conservation")
        return report

    def submit(self, line):
        fields = line.split()
        if not fields:
            return ""
        op = fields[0]
        try:
            if op == "CREATE":
                return self.create(fields)
            if op == "START" and len(fields) == 1:
                if self.baseline is not None:
                    raise ValueError("AlreadyStarted")
                self.baseline = self.totals()
                return "Started\n"
            if op == "ACCOUNT" and len(fields) == 2:
                return self.account_line(number(fields[1], MAX_ID), self.holds())
            if op == "PORTFOLIO" and len(fields) == 1:
                return self.portfolio()
            if op in ("START", "ACCOUNT", "PORTFOLIO"):
                raise ValueError("Syntax")
        except ValueError as error:
            return f"Rejected({error})\n"
        return self.trade(line)
