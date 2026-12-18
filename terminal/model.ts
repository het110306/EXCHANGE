import type {Snapshot,Trade,Book,Update,Level} from './wire'
export type Sample={seq:string,book:Book}
export type State=Snapshot & {ticks:Record<string,bigint>, tape:Record<string,Trade[]>, samples:Record<string,Sample[]>}
export const sum=(rows:Level[])=>rows.reduce((s,r)=>s+BigInt(r.lots),0n)
export function money(n:string|bigint|null){
  if(n===null)return '—'
  const v=BigInt(n), a=v<0n?-v:v
  return (v<0n?'-':'')+(a/100n).toLocaleString('en-IN')+'.'+String(a%100n).padStart(2,'0')
}
export function paise(s:string){
  if(!/^\d+(\.\d{1,2})?$/.test(s)) throw Error('Enter a price with at most two decimals')
  const [a,b='']=s.split('.')
  return BigInt(a)*100n+BigInt(b.padEnd(2,'0'))
}
export function metrics(b:Book,t:Trade[],tick:bigint){
  const bids=sum(b.bids), asks=sum(b.asks), volume=sum(t)
  const value=t.reduce((v,r)=>v+BigInt(r.ticks)*tick*BigInt(r.lots),0n)
  const {best_bid_ticks:x,best_ask_ticks:y}=b.stats
  const half=x&&y?(BigInt(x)+BigInt(y))*tick:null
  return {volume,mid:half===null?'—':money(half/2n)+(half%2n?'5':''),
    vwap:volume?money((value+volume/2n)/volume):'—',
    imbalance:bids+asks?money(10000n*(bids-asks)/(bids+asks))+'%':'—'}
}
export function candles(t:Trade[],size:number){
  const bars=[]
  for(let i=0;i<t.length;i+=size){
    const group=t.slice(i,i+size),p=group.map(r=>BigInt(r.ticks))
    bars.push({seq:group[0].taker,volume:sum(group),ohlc:[p[0],p[p.length-1],
      p.reduce((a,b)=>a<b?a:b),p.reduce((a,b)=>a>b?a:b)]})
  }
  return bars
}
export function apply(s:State,u:Update):State{
  if(BigInt(u.sequence)!==BigInt(s.sequence)+1n || u.account.trader!==s.account.trader)throw Error('Gap')
  const n={...s,sequence:u.sequence,account:u.account,portfolio:u.portfolio}
  const m=u.market
  if(!m)return n
  const k=m.symbol, b=s.books.find(x=>x.symbol===k)!
  function levels(rows:Level[],side:'buy'|'sell'){
    const map=new Map(rows.map(r=>[r.ticks,r.lots]))
    for(const c of m!.changes)if(c.side===side){
      if(c.lots==='0')map.delete(c.ticks)
      else map.set(c.ticks,c.lots)
    }
    return Array.from(map,([ticks,lots])=>({ticks,lots})).sort((x,y)=>
      (side==='buy'?-1:1)*(BigInt(x.ticks)<BigInt(y.ticks)?-1:1))
  }
  const book={symbol:k,stats:m.stats,bids:levels(b.bids,'buy'),asks:levels(b.asks,'sell')}
  n.books=s.books.map(r=>r===b?book:r)
  n.tape={...s.tape,[k]:s.tape[k].concat(m.trades)}
  n.samples={...s.samples,[k]:[...s.samples[k].slice(-159),{seq:u.sequence,book}]}
  return n
}

// Store unrounded ratios in ticks until chart projection. Include the forming bar.
export function studies(t:Trade[],size:number){
  const bars=candles(t,size)
  let volume=0n,value=0n
  return bars.map((bar,i)=>{
    for(const r of t.slice(i*size,(i+1)*size)){
      volume+=BigInt(r.lots)
      value+=BigInt(r.ticks)*BigInt(r.lots)
    }
    const average=(window:number)=>i+1<window?null:{
      numerator:bars.slice(i+1-window,i+1).reduce((v,r)=>v+r.ohlc[1],0n),
      denominator:BigInt(window)
    }
    return {...bar,vwap:{numerator:value,denominator:volume},fast:average(10),slow:average(20)}
  })
}
