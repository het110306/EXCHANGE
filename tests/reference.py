"""Independent SIM model. Select the best executable order by a linear scan."""

from dataclasses import dataclass
from itertools import groupby
from typing import Optional

MAX_ID = 2**64 - 1
MAX_FIELD = 2**32 - 1


def number(text, maximum):
    if not text.isascii() or not text.isdecimal():
        raise ValueError("InvalidInteger")
    digits = text.lstrip("0")
    if not digits:
        raise ValueError("ZeroValue")
    # Bound the conversion even on Python versions with a decimal digit limit.
    if len(digits) > len(str(maximum)) or int(digits) > maximum:
        raise ValueError("OutOfRange")
    return int(digits)


@dataclass
class Order:
    id: int
    owner: int
    side: str
    remaining: int
    price: Optional[int]
    budget: Optional[int] = None


@dataclass
class Cancel:
    owner: int
    target: int


def parse(sequence, line):
    fields = line.split()
    if len(fields) == 3 and fields[0] == "CANCEL":
        return Cancel(number(fields[1], MAX_ID), number(fields[2], MAX_ID))
    if len(fields) == 5 and fields[0] == "MARKET" and fields[2] == "BUY":
        return Order(sequence, number(fields[1], MAX_ID), "BUY",
                     number(fields[3], MAX_FIELD), None, number(fields[4], 2**128 - 1))
    if len(fields) == 4 and fields[0] == "MARKET" and fields[2] == "SELL":
        return Order(sequence, number(fields[1], MAX_ID), "SELL",
                     number(fields[3], MAX_FIELD), None)
    if len(fields) != 5 or fields[0] != "LIMIT":
        raise ValueError("Syntax")
    owner = number(fields[1], MAX_ID)
    if fields[2] not in ("BUY", "SELL"):
        raise ValueError("Syntax")
    return Order(sequence, owner, fields[2], number(fields[3], MAX_FIELD),
                 number(fields[4], MAX_FIELD))


class Reference:
    def __init__(self, tick_paise=5):
        self.tick_paise = tick_paise
        self.sequence = 0
        self.live = []

    def submit(self, line):
        if not line.strip():
            return ""
        if self.sequence == MAX_ID:
            raise OverflowError("SequenceExhausted")
        self.sequence += 1
        result = [f"SIM #{self.sequence}"]
        try:
            order = parse(self.sequence, line)
        except ValueError as error:
            result.append(f"Rejected({error})")
        else:
            outcome = self.cancel(order) if isinstance(order, Cancel) else self.match(order, result)
            result.append(outcome)

        result.append("BIDS " + self.depth("BUY"))
        result.append("ASKS " + self.depth("SELL"))
        return "\n".join(result) + "\n"

    def cancel(self, request):
        for order in self.live:
            if order.id == request.target:
                if order.owner != request.owner:
                    return "Rejected(NotOwner)"
                self.live.remove(order)
                return f"Cancelled({order.id}, {order.remaining})"
        return "Rejected(UnknownOrder)"

    def match(self, order, events):
        # Lower ask is better for a buyer. Negate bid prices for a seller.
        sign = 1 if order.side == "BUY" else -1
        while order.remaining:
            eligible = (other for other in self.live
                        if other.side != order.side
                        and (order.price is None or sign * other.price <= sign * order.price))
            maker = min(eligible, key=lambda o: (sign * o.price, o.id), default=None)
            if maker is None:
                if order.price is None:
                    return f"Expired({order.remaining}, NoLiquidity)"
                self.live.append(order)
                return f"Rested({order.remaining})"
            if maker.owner == order.owner:
                return f"Expired({order.remaining}, SelfTrade)"

            size = min(maker.remaining, order.remaining)
            if order.budget is not None:
                cost = self.tick_paise * maker.price
                size = min(size, order.budget // cost)
                if not size:
                    return f"Expired({order.remaining}, Budget)"
                order.budget -= cost * size
            events.append(f"TRADE maker={maker.id} taker={order.id} "
                          f"lots={size} ticks={maker.price}")
            maker.remaining -= size
            order.remaining -= size
            if not maker.remaining:
                self.live.remove(maker)
        return "Filled"

    def depth(self, side):
        # Stable sort retains arrival order within a price.
        visible = sorted((o for o in self.live if o.side == side),
                         key=lambda o: o.price, reverse=side == "BUY")
        levels = []
        for price, group in groupby(visible, key=lambda o: o.price):
            queue = ",".join(f"#{o.id}:T{o.owner}x{o.remaining}" for o in group)
            levels.append(f"{price}[{queue}]")
        return " ".join(levels) or "-"
