import assert from 'node:assert/strict'
import {money,paise,candles,metrics,apply} from './model.ts'

assert.equal(paise('9007199254740993.01'),900719925474099301n)
assert.equal(money(-1n),'-0.01')
assert.throws(()=>paise('1.001'))
const trades=[{taker:'12',ticks:'10',lots:'2'},{taker:'13',ticks:'13',lots:'1'},{taker:'14',ticks:'11',lots:'5'}]
assert.deepEqual(candles(trades,3),[{seq:'12',volume:8n,ohlc:[10n,11n,10n,13n]}])
assert.equal(candles(trades,2)[1].volume,5n)
const book={symbol:'ALPHA',stats:{best_bid_ticks:'10',best_ask_ticks:'11'},bids:[{ticks:'10',lots:'3'}],asks:[{ticks:'11',lots:'1'}]}
assert.deepEqual(metrics(book,trades,5n),{volume:8n,mid:'0.525',vwap:'0.55',imbalance:'50.00%'})
assert.deepEqual(metrics({stats:{},bids:[],asks:[]},[],1n),{volume:0n,mid:'—',vwap:'—',imbalance:'—'})
const s={sequence:'9007199254740992',account:{trader:'1'},books:[book],samples:{ALPHA:[]},tape:{ALPHA:[]}}
const delta={sequence:'9007199254740993',account:s.account,market:{symbol:'ALPHA',trades,changes:[{side:'sell',ticks:'11',lots:'0'}]}}
assert.throws(()=>apply(s,{...delta,sequence:'9007199254740994'}))
const next=apply(s,delta)
assert.equal(next.books[0].asks.length,0)
assert.equal(book.asks.length,1)
assert.deepEqual(next.tape.ALPHA,trades)
assert.throws(()=>apply(next,delta))
console.log('12 exact arithmetic and feed assertions passed')
import {studies} from './model.ts'
const bars=studies(Array.from({length:40},(_,i)=>({ticks:String(i+1),lots:String(i+1),taker:String(i+1)})),2)
assert.equal(bars[8].fast,null)
assert.deepEqual(bars[9].fast,{numerator:110n,denominator:10n})
assert.deepEqual(bars[19].slow,{numerator:420n,denominator:20n})
assert.deepEqual(bars[1].vwap,{numerator:30n,denominator:10n})
console.log('4 overlay checks passed')
import {defaults,empty,analyze} from './research.ts'
// A sweep breaches the baseline during the shock. Only a later print confirms recovery.
const window={...defaults,baseline:1,shock:1,recovery:2}
const row=(p,bid,fills)=>({asset:0,books:[[p,bid,0,null],[null,0,0,null],[null,0,0,null]],
  equity:null,orders:fills.length?1:0,rejects:0,blocked:0,fills})
const rows=[row(100,10,[[100,1,100,true]]),row(90,0,[[100,2,100,false],[90,1,100,false]]),row(90,0,[])]
const metricsFor=()=>analyze({...empty(),rows},window).markets[0].metrics
assert.equal(metricsFor().drawdown,10)
assert.equal(metricsFor().depletion,100)
assert.equal(metricsFor().slippage,10/3)
assert.equal(metricsFor().spreadExpansion,null)
assert.equal(metricsFor().recoveryStatus,'censored')
assert.equal(metricsFor().recovery,null)
rows.push(row(100,0,[[100,1,100,true]]))
assert.equal(metricsFor().recovery,2)
console.log('7 stress metric assertions passed')
