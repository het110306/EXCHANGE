export type Decimal = string
export type SymbolName = 'ALPHA' | 'BETA' | 'GAMMA'
export type Level = { ticks: Decimal, lots: Decimal }
export type Change = Level & { side: 'buy' | 'sell' }
export type Trade = Level & { maker: Decimal, taker: Decimal }
export type Stats = {
  best_bid_ticks: Decimal | null, best_ask_ticks: Decimal | null,
  spread_ticks: Decimal | null, last_ticks: Decimal | null,
  trade_count: Decimal, volume_lots: Decimal
}
export type Book = { symbol: SymbolName, bids: Level[], asks: Level[], stats: Stats }
export type Account = {
  trader: Decimal, available_paise: Decimal, held_paise: Decimal,
  orders: (Change & { symbol: SymbolName, order_id: Decimal })[]
}
export type Pnl = { realized_paise: Decimal, unrealized_paise: Decimal | null }
export type Position = Pnl & {
  symbol: SymbolName, mark_ticks: Decimal | null,
  available_lots: Decimal, held_lots: Decimal,
  cost_paise: Decimal, value_paise: Decimal | null
}
export type Portfolio = Pnl & { positions: Position[], equity_paise: Decimal | null }
export type PrivateView = { sequence: Decimal, account: Account, portfolio: Portfolio }
export type Snapshot = PrivateView & { type: 'snapshot', books: Book[] }
export type Update = PrivateView & {
  type: 'update',
  market: null | { symbol: SymbolName, changes: Change[], trades: Trade[], stats: Stats }
}
export type Problem = { error: { code: string } }
export type Feed = Snapshot | Update | Problem | { type: 'gap' }
export type Receipt = {
  sequence: Decimal, request_id: string, symbol: SymbolName, trades: Trade[],
  unfilled_lots: Decimal, order_id?: Decimal, error?: { code: string },
  status: 'rested' | 'filled' | 'cancelled' | 'expired_self_trade' |
          'expired_budget' | 'expired_no_liquidity' | 'rejected'
}
