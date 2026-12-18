import {useEffect,useState} from 'react'
import {Chart} from './Chart'
import {sum,metrics,money,type State} from './model'
import type {Book} from './wire'
type Health=Record<string,string>
export function Micro({s,b}:{s:State,b:Book}){
  const k=b.symbol, t=s.tape[k]
  const rows=Array.from({length:Math.max(b.asks.length,b.bids.length)},(_,i)=>{
    const bid=b.bids[i],ask=b.asks[i],tick=s.ticks[k]
    return <tr key={i}><td>{i+1}</td><td>{bid?.lots??'—'}</td><td className="green">{bid?money(BigInt(bid.ticks)*tick):'—'}</td>
      <td className="red">{ask?money(BigInt(ask.ticks)*tick):'—'}</td><td>{ask?.lots??'—'}</td></tr>
  })
  return <main className="micro">
    <section><h3>Cumulative depth <small>{k} / PRICE ₹ × LOTS</small></h3><Chart s={s} b={b} mode="Depth" size={5}/></section>
    <section><h3>Level analysis <small>BY DISTANCE FROM TOUCH</small></h3><div className="scroll"><table><thead><tr>{['Rank','Lots','Bid ₹','Ask ₹','Lots'].map((n,i)=><th key={i}>{n}</th>)}</tr></thead><tbody>{rows}</tbody></table>{!rows.length&&<center>No resting orders</center>}</div>
    <div className="balance">BID {String(sum(b.bids))}　/　ASK {String(sum(b.asks))}　　{metrics(b,t,s.ticks[k]).imbalance}</div></section>
    <section><h3>Liquidity history <small>SEQUENCE / <b className="green">BID</b> + <b className="red">ASK</b> LOTS</small></h3><Chart s={s} b={b} mode="Liquidity" size={5}/></section>
    <section><h3>Cross-market summary <small>SESSION</small></h3><table><thead><tr>{['Symbol','Spread ₹','VWAP ₹','Lots','Imbalance'].map(v=><th key={v}>{v}</th>)}</tr></thead>
    <tbody>{s.books.map(r=>{
      const key=r.symbol,tick=s.ticks[key],m=metrics(r,s.tape[key],tick)
      return <tr key={key}><td>{key}</td><td>{r.stats.spread_ticks?money(BigInt(r.stats.spread_ticks)*tick):'—'}</td><td>{m.vwap}</td><td>{String(m.volume)}</td><td>{m.imbalance}</td></tr>
    })}</tbody></table>
    <h3>Execution size <small>{k} / {t.length} PRINTS</small></h3>
    {[1,2,3,4].map(n=>{
      const count=t.filter(r=>n===4?BigInt(r.lots)>=4n:BigInt(r.lots)===BigInt(n)).length
      return <div key={n} className="meter"><label>{n===4?'4+':n} LOT{n>1?'S':''}</label><div><u style={{width:(t.length?count*100/t.length:0)+'%'}}/></div>{count}</div>
    })}
    </section>
  </main>
}

export function rate(h?:Health){
  return h&&BigInt(h.uptime_ms)?money(BigInt(h.processed)*100000n/BigInt(h.uptime_ms)):'—'
}
export function service(h?:Health){
  return h?.mean_service_ns?money(BigInt(h.mean_service_ns)/10n):'—'
}
export function useHistory(h?:Health){
  const [samples,save]=useState<Health[]>([])
  useEffect(()=>{save(old=>!h?[]:old.length&&BigInt(h.uptime_ms)<BigInt(old.at(-1)!.uptime_ms)?[h]:[...old.slice(-89),h])},[h])
  return samples
}
function Trace({rows,latency=false}:{rows:Health[],latency?:boolean}){
  const values=rows.map(r=>latency?service(r):rate(r)).map(v=>Number(v.replaceAll(',','')))
  const observed=values.filter(Number.isFinite)
  const peak=observed.length?Math.max(...observed):null
  const max=peak||1
  return <section><h3>{latency?'Mean command service':'Process throughput'}<small>PROCESS AVERAGE / 2 S POLL</small></h3>
    <div className="readout">{latency?service(rows.at(-1)):rate(rows.at(-1))} <small>{latency?'µs':'cmd/s'}</small></div>
    {observed.length<2?<center>Waiting for comparable samples</center>:
      <div className="plot">
        <div className="scale">{[1,.75,.5,.25,0].map(n=><span key={n}>{(max*n).toFixed(2)}</span>)}</div>
        <div className="trace">
          {[0,25,50,75,100].map(n=><div key={n} style={{top:n+'%'}}/>)}
          {values.map((v,i)=><span key={i} title={'Uptime '+rows[i].uptime_ms+' ms · '+(Number.isFinite(v)?v+(latency?' µs':' cmd/s'):'unavailable')}>
            {Number.isFinite(v)&&<u style={{height:(v/max*100)+'%',background:latency?'#b7c4d3':'#ffa52b'}}/>}
          </span>)}
        </div>
        <div className="times"><span>+{rows[0].uptime_ms} ms</span>PROCESS UPTIME<span>+{rows.at(-1)!.uptime_ms} ms</span></div>
      </div>}
    <div className="balance">{rows.length} SAMPLES　 /　 MAX {peak?.toFixed(2)??'—'}</div>
  </section>
}
export function System({h,rows,status,seq}:{h?:Health,rows:Health[],status:string,seq:string}){
  if(!h)return <center>Gateway health unavailable</center>
  const groups=[
    [['Gateway',h.status],['Writer mode',h.mode],['Process uptime (ms)',h.uptime_ms],['Processed',h.processed],['Queue depth',h.queue_depth+' / '+h.queue_capacity],['Queue full',h.queue_full],['Duplicate hits',h.duplicates],['ID conflicts',h.conflicts]],
    [['WebSocket',status],['Feed sequence',seq],['Last polled sequence',h.sequence],['Subscribers',h.subscribers],['Server resyncs',h.resyncs],['Mean service (ns)',h.mean_service_ns??'—'],['Health interval','2 s'],['Access','Loopback only']]
  ]
  return <main className="system"><Trace rows={rows}/><Trace rows={rows} latency/>
  {groups.map((g,i)=><section key={i}><h3>{i?'Transport & synchronization':'Sequencer & admission'} <small>{i?'WS / HTTP':'RUST'}</small></h3><div className="scroll"><table><tbody>{g.map(([name,v])=><tr key={name}><td>{name}</td><td>{v}</td></tr>)}</tbody></table></div></section>)}</main>
}
