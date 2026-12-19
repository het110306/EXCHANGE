import {useState,useRef} from 'react'
import {createRoot} from 'react-dom/client'
import {useFeed,api} from './feed'
import {metrics,sum,money,paise,type State} from './model'
import type {Book,Trade,Level,Receipt} from './wire'
import {seed} from './seed'
import {Chart} from './Chart'
import {Micro,System,rate,service,useHistory} from './Analytics'
import {Command,pages,Split} from './Controls'
import './style.css'
import {Crisis} from './Crisis'
import {Agents} from './Agents'

const logo=<strong><svg width="28" height="26" viewBox="0 0 28 26" fill="#ffa427"><path d="M0 2h27l-5 6H0zm0 9h19l-5 5H0zm0 8h11l-5 6H0zm27-8v14H13z"/></svg>EXCHANGE</strong>
const tone=(n:bigint)=>n>0n?'green':n<0n?'red':''
const field=(name:string,value:string,css='')=><div><small>{name}</small><span className={css}>{value}</span></div>
function App(){
  const [keys,login]=useState<string[]>(),[index,switchTo]=useState(0),[error,msg]=useState('')
  const [demo,setDemo]=useState('Live simulation')
  if(!keys)return <main className="login"><form onSubmit={async e=>{
    e.preventDefault()
    const tokens=String(new FormData(e.currentTarget).get('tokens')).trim().split(/\s+/)
    msg('Connecting…')
    try{
      if(tokens.length!==2)throw Error('Paste both simulation tokens')
      const accounts=await Promise.all(tokens.map(t=>api(t,'account')))
      if(accounts.some((r,i)=>r.account?.trader!==String(i+1)))throw Error('Check credentials and account order')
      msg('');setDemo('Live simulation');login(tokens)
    }catch(e){msg(e instanceof TypeError?'Gateway unavailable':String(e))}
  }}>{logo}<h2>Simulation terminal</h2><p>Paste the token pair from the local launcher. Credentials stay in memory until you disconnect.</p>
  <input autoComplete="off" type="password" name="tokens" placeholder="Account 01 and 02 tokens" required/><button className="primary">Connect to exchange</button><p>{error}</p></form></main>
  return <Desk session={demo} describe={setDemo} key={index} keys={keys} i={index} change={()=>switchTo(1-index)} exit={()=>login(undefined)}/>
}
type Intent=Record<string,string>
function Desk({keys,i,change,exit,session,describe}:{session:string,describe:(v:string)=>void,keys:string[],i:number,change:()=>void,exit:()=>void}){
  const token=keys[i],{state:s,status,health:h}=useFeed(token)
  const [selected,select]=useState(0), [view,page]=useState(0),[mode,chart]=useState('Price'),[size,group]=useState(5)
  const [side,choose]=useState('buy'),[kind,type]=useState('limit'),[qty,lots]=useState('1'),[price,setPrice]=useState('')
  const [notice,notify]=useState(''),[busy,lock]=useState(false),[retry,remember]=useState<Intent>()
  const guard=useRef(false)
  const disabled=busy||status!=='Synced'||!!retry||!h
  const [width,resize]=useState(56)
  const [studies,toggle]=useState(['VWAP','SMA10'])
  const history=useHistory(h)
  function run(text:string){
    const key=text.toUpperCase()
    const workspace=pages.findIndex(v=>v.toUpperCase()===key)
    const instrument=s?.books.findIndex(v=>v.symbol===key)??-1
    const plot=['Price','Depth','Liquidity'].find(v=>v.toUpperCase()===key)
    if(workspace>=0)page(workspace)
    else if(instrument>=0){select(instrument);reset();page(0)}
    else if(plot){page(0);chart(plot)}
    else return false
    return true
  }
  const header=<header>{logo}<nav>{pages.map((v,j)=><button key={v} aria-label={v} className={view===j?'active':''} onClick={()=>page(j)}><kbd>{j+1}</kbd>{v}</button>)}</nav>
    <Command run={run}/>
    <em>{status==='Synced'?session:status}</em>
    <button className="switch" disabled={busy||!!retry} onClick={change}>Account 0{i+1}　⇄</button>
    <button onClick={exit} disabled={busy} title="Disconnect">⏻</button></header>
  if(!s)return <>{header}<center>{status}</center></>
  const a=s.account,p=s.portfolio,b=s.books[selected],k=b.symbol,t=s.tape[k],tick=s.ticks[k],st=b.stats
  const px=(v:string|null)=>v?money(BigInt(v)*tick):'—'
  const m=metrics(b,t,tick)
  const market=kind==='market',buy=side==='buy'
  const available=p.positions.find(v=>v.symbol===k)!
  const mark=st.last_ticks
  const suggested=px((buy?st.best_bid_ticks:st.best_ask_ticks)??mark).replaceAll(',','')
  const input=price
  let total=0n
  try{total=paise(input)*(market?1n:BigInt(qty))}catch{}
  function reset(){setPrice('');if(!retry&&!busy)notify('')}
  async function send(intent:Intent){
    if(guard.current||status!=='Synced')return
    guard.current=true;lock(true);notify('Submitting…')
    try{
      const r:Receipt=await api(token,intent.order_id?'cancellations':'orders',intent)
      // A failed retry at admission says nothing about the original submission.
      if(!r.status&&(!r.error||retry))throw Error()
      remember(undefined)
      notify(r.error?'Rejected · '+r.error.code:'#'+r.sequence+' · '+r.symbol+' '+r.status.replaceAll('_',' ')+' · '+sum(r.trades)+' filled · '+r.unfilled_lots+' unfilled')
    }catch{remember(intent);notify(intent.symbol+' unconfirmed · verify same session before retry')}
    finally{setTimeout(()=>{guard.current=false;lock(false)},550)}
  }
  function submit(){
    if(disabled)return
    try{
      const order:Intent={request_id:crypto.randomUUID(),symbol:k,lots:qty,kind:market?'market_'+side:'limit'}
      if(!/^[1-9]\d*$/.test(qty))throw Error('Enter positive whole lots')
      if(!market){
        const value=paise(input)
        if(!value||value%tick)throw Error('Tick size ₹'+money(tick))
        order.side=side;order.ticks=String(value/tick)
      }else if(buy)order.budget_paise=String(paise(input))
      send(order)
    }catch(e){notify(String(e))}
  }
  async function demo(){
    if(guard.current)return
    guard.current=true
    lock(true)
    describe('Seeding 1977')
    try{await seed(keys,n=>notify('Seeding · '+n+' / 1488'));describe('Seeded demo · 1977');notify('Demo complete · seed 1977')}
    catch(e){describe('Partial demo');notify(String(e))}finally{guard.current=false;lock(false)}
  }
  const orders=<section className="orders"><h3>Open orders <i>{a.orders.length}</i><small>ACCOUNT 0{i+1}　/　ALL INSTRUMENTS</small></h3><div className="scroll"><table><thead><tr>{['Order','Symbol','Side','Limit ₹','Open lots','Notional ₹','Status','Action'].map(v=><th key={v}>{v}</th>)}</tr></thead>
    <tbody>{a.orders.map(o=><tr key={o.order_id}><td>#{o.order_id}</td><td>{o.symbol}</td><td className={o.side==='buy'?'green':'red'}>{o.side}</td><td>{money(s.ticks[o.symbol]*BigInt(o.ticks))}</td><td>{o.lots}</td><td>{money(s.ticks[o.symbol]*BigInt(o.ticks)*BigInt(o.lots))}</td><td>LIVE</td><td><button disabled={disabled} onClick={()=>send({symbol:o.symbol,order_id:o.order_id,request_id:crypto.randomUUID()})}>Cancel</button></td></tr>)}</tbody></table>{!a.orders.length&&<center>No open orders</center>}</div></section>
  function ladder(rows:Level[],ask:boolean){
    let total=0n
    const max=[...b.bids,...b.asks].reduce((n,l)=>BigInt(l.lots)>n?BigInt(l.lots):n,1n)
    const lines=rows.map(l=>{
      total+=BigInt(l.lots)
      return <button key={l.ticks} className={'line '+(ask?'red':'green')} onClick={()=>{type('limit');setPrice(px(l.ticks).replaceAll(',',''))}}>
        <u style={{width:Number(BigInt(l.lots)*100n/max)+'%'}}/><span>{px(l.ticks)}</span><span>{l.lots}</span><span>{String(total)}</span></button>
    })
    return <div className={'levels '+(ask?'ask':'')}>{lines.length?lines:<center>No {ask?'asks':'bids'}</center>}</div>
  }
  return <>{header}
  <div className="strip"><label>{view===5?"MAIN VENUE":"MARKET WATCH"}</label>{s.books.map((book,j)=><Watch key={book.symbol} s={s} b={book} active={selected===j} click={()=>{select(j);reset()}}/>)}<small>INR　/　SESSION Δ</small></div>
  {!h&&<aside>Awaiting gateway health · trading paused</aside>}
  {status!=='Synced'&&<aside>Stale data · {status} · trading paused</aside>}
  {s.sequence==='0'&&view<4&&<aside>Empty simulated session <button disabled={disabled} onClick={demo}>Load seeded demo →</button></aside>}
  <Crisis token={token} visible={view===5}/>
  {view===5?null:view===4?<Agents token={token} disabled={disabled}/>:view===3?<System h={h} rows={history} seq={s.sequence} status={status}/>:view===1?<main className="portfolio">
    <section className="metrics">{field('Equity ₹',money(p.equity_paise))}{field('Available cash ₹',money(a.available_paise))}{field('Reserved cash ₹',money(a.held_paise))}
    {field('Realized P&L ₹',money(p.realized_paise),tone(BigInt(p.realized_paise)))}{field('Unrealized P&L ₹',money(p.unrealized_paise),tone(BigInt(p.unrealized_paise??0)))}</section>
    <section><h3>Position ledger <small>FIFO COST BASIS　/　INR</small></h3><table><thead><tr>{['Instrument','Available','Reserved','Total cost ₹','Mark ₹','Value ₹','NAV weight','Realized ₹','Unrealized ₹'].map(v=><th key={v}>{v}</th>)}</tr></thead>
    <tbody>{p.positions.map(r=><tr key={r.symbol}><td>{r.symbol}</td><td>{r.available_lots}</td><td>{r.held_lots}</td><td>{money(r.cost_paise)}</td><td>{r.mark_ticks?money(BigInt(r.mark_ticks)*s.ticks[r.symbol]):'—'}</td><td>{money(r.value_paise)}</td><td>{r.value_paise!==null&&BigInt(p.equity_paise??0)>0n?money(BigInt(r.value_paise)*10000n/BigInt(p.equity_paise!))+'%':'—'}</td><td className={tone(BigInt(r.realized_paise))}>{money(r.realized_paise)}</td><td className={tone(BigInt(r.unrealized_paise??0))}>{money(r.unrealized_paise)}</td></tr>)}</tbody></table></section>
    <section className="allocation"><h3>Asset allocation <small>MARKED PORTFOLIO / INCLUDING RESERVES</small></h3>
    {BigInt(p.equity_paise??0)>0n?<div>{[['Cash',BigInt(a.available_paise)+BigInt(a.held_paise)],...p.positions.map(r=>[r.symbol,BigInt(r.value_paise??0)])].map(([key,value])=>{
      const share=BigInt(value)*10000n/BigInt(p.equity_paise!)
      return <div key={key.toString()}><label>{key.toString()}　{money(share)}%</label><div><u style={{width:Number(share)/100+'%'}}/></div></div>
    })}</div>:<center>Weights unavailable</center>}</section>
    <div className="history">{orders}<Tape tick={tick} t={t} px={px} name={k+' · market history'}/></div>
    <p>— No execution mark available. History includes all participants.</p>
  </main>:<>
  <div className="metrics"><h2>{k} <small>/ INR</small></h2>{field('Last ₹',px(mark))}{field('Spread ₹',px(st.spread_ticks))}{field('Mid ₹',m.mid)}{field('VWAP ₹',m.vwap)}{field('Volume',String(m.volume))}{field('Imbalance',m.imbalance)}</div>
  {view===2?<Micro s={s} b={b}/>:<main className="grid" style={{'--split':width+'%'} as React.CSSProperties}>
    <Split move={resize}/>
    <section className="graph"><nav>{['Price','Depth','Liquidity'].map(v=><button key={v} className={v===mode?'active':''} onClick={()=>chart(v)}>{v}</button>)}
    {mode==='Price'&&<div className="studies">{['VWAP','SMA10','SMA20'].map(v=><button key={v} aria-label={v} aria-pressed={studies.includes(v)} onClick={()=>toggle(studies.includes(v)?studies.filter(r=>r!==v):[...studies,v])}>{v}</button>)}</div>}
    {mode==='Price'&&<select aria-label="Executions per bar" value={size} onChange={e=>group(Number(e.target.value))}>{[2,5,10,20].map(v=><option key={v} value={v}>{v} fills / bar</option>)}</select>}</nav>
    <small>{mode==='Price'?'OHLCV   /   ₹   ·   first execution sequence':mode==='Depth'?'Cumulative lots   /   price ₹':'Observed depth   /   sequence   ·   green bids   /   red asks'}</small>
    <Chart overlays={studies} s={s} b={b} mode={mode} size={size}/></section>
    <section className="book"><h3>Market depth <small>Tick ₹{money(tick)}</small></h3><div className="line"><small>Price ₹</small><small>Lots</small><small>Total</small></div>
    {ladder(b.asks,true)}<div className="middle">{px(mark)} <small>Spread {px(st.spread_ticks)}</small></div>{ladder(b.bids,false)}</section>
    <section className="ticket"><h3>Execution ticket <small>{k}</small></h3>
    <div className="sides">{['buy','sell'].map(v=><button key={v} className={v===side?v:''} onClick={()=>{choose(v);reset()}}>{v}</button>)}</div>
    <nav>{['limit','market'].map(v=><button key={v} className={v===kind?'active':''} onClick={()=>{type(v);reset()}}>{v}</button>)}</nav>
    <label>Quantity · lots<input value={qty} inputMode="numeric" onChange={e=>lots(e.target.value)}/></label>
    {(!market||buy)&&<label>{market?'Budget':'Limit price'} · ₹<input value={price} placeholder={market||suggested==='—'?'0.00':'e.g. '+suggested} onChange={e=>setPrice(e.target.value)}/></label>}
    <div className="quotes">{[st.best_bid_ticks,st.best_ask_ticks].map((q,j)=>
      <button key={j} className={j?'red':'green'} disabled={!q} onClick={()=>{type('limit');setPrice(px(q).replaceAll(',',''))}}>{j?'ASK':'BID'} {px(q)}</button>)}</div>
    <div>Available<span>{buy?'₹'+money(a.available_paise):available.available_lots+' lots'}</span></div>
    <div>{market?(buy?'Budget':'Execution'):'Notional'}<span>{market&&!buy?'Best available':total?'₹'+money(total):'—'}</span></div>
    <div>Reserved<span>{buy?'₹'+money(a.held_paise):available.held_lots+' lots'}</span></div>
    <div>Position<span>{String(BigInt(available.available_lots)+BigInt(available.held_lots))} lots</span></div>
    <div>Order validity<span>{market?'Immediate':'Session'}</span></div>
    <button disabled={disabled} className={'primary '+side} onClick={submit}>{side} {k}</button></section>
    {orders}<Tape tick={tick} t={t} px={px} name={k+" · Time & sales"}/>
  </main>}</>}
  {notice&&<aside role="status">{notice}{retry?<button disabled={busy||status!=='Synced'||!h} onClick={()=>send(retry)}>Retry same ID</button>:<button onClick={()=>notify('')}>×</button>}</aside>}
  <footer><span className={status==='Synced'?'online':'offline'}>●　WS {status}</span>Seq #{s.sequence}<span>{h?.mode??'Health unavailable'}</span>
  <span>Avg {rate(h)} cmd/s</span>
  <span>Mean service {service(h)} µs</span>Queue {h?h.queue_depth+'/'+h.queue_capacity:'—'}</footer></>
}
function Tape({t,px,name,tick}:{tick:bigint,t:Trade[],px:(s:string)=>string,name:string}){
  return <section className="tape"><h3>{name}<small>{t.length} FILLS</small></h3><div className="scroll"><table><thead><tr><th>Seq</th><th>Price ₹</th><th>Lots</th><th>Value ₹</th><th>Maker</th></tr></thead>
  <tbody>{t.slice().reverse().map((r,i)=><tr key={r.maker+'-'+r.taker}><td>#{r.taker}</td><td className={tone(BigInt(r.ticks)-BigInt(t[t.length-i-2]?.ticks??r.ticks))}>{px(r.ticks)}</td><td>{r.lots}</td><td>{money(BigInt(r.ticks)*tick*BigInt(r.lots))}</td><td>#{r.maker}</td></tr>)}</tbody></table>{!t.length&&<center>No executions</center>}</div></section>
}
function Watch({s,b,active,click}:{s:State,b:Book,active:boolean,click:()=>void}){
  const k=b.symbol,t=s.tape[k],prices=t.slice(-90).map(v=>Number(v.ticks)),low=Math.min(...prices),range=Math.max(...prices)-low
  const last=BigInt(t.at(-1)?.ticks??0),first=BigInt(t[0]?.ticks??0),diff=last-first
  return <button title="Change from first trade · last 90 executions" className={active?'chosen':''} onClick={click}><b>{k}</b>
  <span>{last?'₹'+money(last*s.ticks[k]):'—'}</span><span className={tone(diff)}>{first?(diff>0?'+':'')+money(diff*10000n/first)+'%':'—'}</span>
  <svg width="76" height="20" viewBox="0 0 98 30" className={tone(diff)}><polyline points={prices.map((p,i)=>i*97/Math.max(1,prices.length-1)+','+(28-26*(p-low)/(range||1))).join(' ')} stroke="currentColor" fill="none" strokeWidth="1.4"/></svg></button>
}
createRoot(document.getElementById('root')!).render(<App/>)
