import {memo,useEffect,useState,useRef} from 'react'
import {api} from './feed'
import {money} from './model'
import './agents.css'

const families=['Maker','Momentum','Reversion','Noise','Fundamental','Taker']
const settings=['Half width · t','Trend · t','Z × 100','Market %','Edge · t','Buy %']
const preset=(n:number)=>[3,1,1,2,1,2].map(q=>q*n/10)
const defaults={seed:1977,counts:preset(10),parameters:[2,2,100,45,2,50],window:8,skew:3,max_lots:4,horizon:2000,speed:20}
type Config=typeof defaults
type Agent={
  id:string,strategy:string,orders:number,rejects:number,fills:number,cap:number,bias:number,
  equity:string|null,realized:string,unrealized:string|null,cash:string,reserved:string,inventory:string[],held:string[],
  drawdown:string|null,curve:[number,string][]
}
type Lab={
  mode:string,sequence:string,config:Config|null,step:number,agents:Agent[],
  markets:{symbol:string,bid:string,ask:string,spread:string|null,sigma:string|null,prints:number,last:string|null}[],
  logs:{id:string,step:number,sequence:string,action:string,result:string,symbol:string,fills:number}[]
}
function outcome(text:string){
  if(text.startsWith('Rejected'))return 'Rejected'
  if(text.startsWith('Cancelled'))return 'Cancelled'
  if(text.startsWith('Expired'))return 'Expired'
  return text
}
function rate(rejects:number,orders:number){
  return orders?money(BigInt(rejects)*10000n/BigInt(orders))+'%':'—'
}
const color=(v:string|bigint|null)=>BigInt(v??0)>0n?'green':BigInt(v??0)<0n?'red':''
const head=(labels:string)=> <thead><tr>{labels.split('|').map(label=><th key={label}>{label}</th>)}</tr></thead>
function Comparison({agents}:{agents:Agent[]}){
  return <section><h3>Strategy comparison <small>AGGREGATE · ₹</small></h3>
    <table>{head('Family|N|Orders|Fills|Reject|Realized|Unreal.')}
    <tbody>{families.map(f=>{
      const cohort=agents.filter(a=>a.strategy===f)
      const sum=(k:'orders'|'fills'|'rejects')=>cohort.reduce((n,a)=>n+a[k],0)
      const r=cohort.reduce((v,a)=>v+BigInt(a.realized),0n)
      const u=cohort.some(a=>a.unrealized===null)?null:cohort.reduce((v,a)=>v+BigInt(a.unrealized!),0n)
      return <tr key={f}><td>{f}</td><td>{cohort.length}</td><td>{sum('orders')}</td><td>{sum('fills')}</td>
        <td>{rate(sum('rejects'),sum('orders'))}</td><td className={color(r)}>{cohort.length?money(r):'—'}</td>
        <td className={color(u)}>{cohort.length?money(u):'—'}</td></tr>
    })}</tbody></table>
    <div className="note">Fills count each agent side. Reject % excludes cancels. t = ticks.</div>
  </section>
}

function Curve({agent:a}:{agent?:Agent}){
  const rows=a?.curve??[]
  const vals=rows.map(r=>BigInt(r[1]))
  const lo=vals.reduce((a,b)=>a<b?a:b,vals[0]),hi=vals.reduce((a,b)=>a>b?a:b,vals[0])
  return <section className="curve"><h3>Marked equity {a?'· #'+a.id:''}<small>₹ / STEP</small></h3>
    {rows.length<2?<center>Awaiting marks and two samples</center>:<>
      <div className="curveTitle">{money(a!.equity)} <small>MAX DD {money(a!.drawdown)}%</small></div>
      <div className="plotLab"><div><span>{money(hi)}</span><span>{money(lo)}</span></div>
        <svg viewBox="0 0 300 90" preserveAspectRatio="none">
          {[2,45,88].map(y=><path key={y} d={'M0 '+y+'h300'} stroke="#313131"/>)}
          <polyline fill="none" stroke="#ffab31" strokeWidth="1.6" vectorEffect="non-scaling-stroke"
            points={vals.map((v,i)=>300*i/(rows.length-1)+','+(hi===lo?45:88-Number((v-lo)*8600n/(hi-lo))/100)).join(' ')}/>
        </svg></div>
      <div className="note">Steps {rows[0][0]}–{rows.at(-1)![0]} · order cap {a!.cap} lots{a!.strategy==='Fundamental'?' · bias '+a!.bias:''}</div>
    </>}
  </section>
}

export const Agents=memo(function Agents({token,disabled}:{token:string,disabled:boolean}){
  const [lab,update]=useState<Lab>(),[config,edit]=useState(defaults),[selected,pick]=useState('3')
  const [error,warn]=useState(''),[stale,offline]=useState(true),[pending,lock]=useState(false)
  const revision=useRef(0)
  const form=useRef<HTMLFormElement>(null)
  const read=async()=>{
    const rev=++revision.current
    try{
      const value=await api(token,'agents')
      if(rev!==revision.current)return
      if(!value.mode)throw Error()
      offline(false);update(value)
      if(value.config)edit(value.config)
    }catch{if(rev===revision.current)offline(true)}
  }
  useEffect(()=>{
    let done=false, timer:number
    async function refresh(){
      if(!pending)await read()
      if(!done)timer=window.setTimeout(refresh,600)
    }
    refresh()
    return ()=>{done=true;clearTimeout(timer);revision.current++}
  },[token,pending])
  const mode=lab?.mode,idle=mode==='Idle',running=mode==='Running',paused=mode==='Paused'
  const total=config.counts.reduce((n,v)=>n+v,0)
  async function control(action:string,speed?:number){
    if(pending||disabled||stale)return
    if(idle&&!form.current?.reportValidity())return
    lock(true);warn('')
    try{
      const r=await api(token,'agents',{action,config:idle?config:undefined,speed})
      if(!r.accepted)warn(r.error?.code??'Control rejected')
    }catch{warn('Control unconfirmed · check current step')}
    finally{lock(false)}
  }
  if(!lab)return <center>{stale?'Connecting to simulation…':'Loading'}</center>
  if(mode==='Unavailable')return <center>This gateway has no agent accounts. Launch the local lab with npm start.</center>
  const selectedAgent=lab.agents.find(a=>a.id===selected)
  const number=(name:string,n:number,change:(v:number)=>void,min=1,max=100)=>
    <input aria-label={name} type="number" disabled={!idle||pending} min={min} max={max} value={Number.isNaN(n)?'':n}
      onChange={e=>change(e.target.valueAsNumber)}/>
  const vector=(k:'counts'|'parameters',i:number,min:number,max:number)=>
    number(families[i]+' '+k,config[k][i],v=>edit({...config,[k]:config[k].map((x,j)=>j===i?v:x)}),min,max)
  const blocked=disabled||pending||stale
  const invalid=idle&&(!(total>=1&&total<=100)||[...config.counts,...config.parameters,config.window,config.skew,config.seed,config.horizon,config.max_lots].some(v=>!Number.isInteger(v)))
  return <main className="lab">
    <div className="simbar">
      <b>{stale?'STALE':mode}</b><span>STEP {lab.step} / {config.horizon}</span>
      <span>SEQ #{lab.sequence}</span>
      <button disabled={blocked||!idle||invalid} onClick={()=>control('start')}>Start</button>
      <button disabled={blocked||!running} onClick={()=>control('pause')}>Pause</button>
      <button disabled={blocked||!paused} onClick={()=>control('resume')}>Resume</button>
      <button disabled={blocked||invalid||!(paused||idle)} onClick={()=>control(idle?'prepare':'step')}>{idle?'Prepare':'Step'}</button>
      <button disabled={blocked||!(paused||running)} onClick={()=>control('stop')}>Stop</button>
      <label>Speed<select aria-label="Speed" disabled={blocked||!(idle||paused||running)} value={config.speed}
        onChange={e=>idle?edit({...config,speed:+e.target.value}):control('speed',+e.target.value)}>
        {Array.from(new Set([1,5,10,20,50,100,config.speed])).map(n=><option key={n} value={n}>{n} steps/s</option>)}
      </select></label>
      <small>{error||(!idle&&!running&&!paused?'Restart lab for a fresh run':invalid?'Choose 1–100 agents and integers':total+' agents · seed '+config.seed)}</small>
    </div>
    <section className="setup"><h3>Population <small>{total} / 100</small></h3>
      <form ref={form} onSubmit={e=>e.preventDefault()}><div className="presets">PRESET {[10,50,100].map(n=>
        <button key={n} disabled={!idle} onClick={()=>edit({...config,counts:preset(n)})}>{n}</button>)}</div>
      {families.map((f,i)=><div key={f}><span>{f}</span>{vector('counts',i,0,100)}
        <label>{settings[i]}</label>{vector('parameters',i,[1,1,1,0,1,0][i],[20,100,500,100,100,100][i])}</div>)}
      <div className="globals">{([['seed','Seed',0,4294967295],['horizon','Stop step',1,10000],['window','Lookback',2,64],
        ['skew','Skew / 10',0,20],['max_lots','Size cap',1,100]] as const).map(([k,name,min,max])=>
          <label key={k}>{name}{number(name,config[k],v=>edit({...config,[k]:v}),min,max)}</label>)}</div>
      </form>
    </section>
    <Comparison agents={lab.agents}/>
    <Curve agent={selectedAgent}/>
    <section className="roster"><h3>Agent ledger <small>CASH ₹ · TOTAL LOTS A / B / G · SELECT ROW FOR EQUITY</small></h3>
      <div className="scroll"><table>{head('ID|Strategy|Free|Held|Inventory|Orders|Fills|Reject|Realized|Unreal.|Equity|Max DD')}
        <tbody>{lab.agents.map(a=><tr key={a.id} className={selected===a.id?'selected':''} onClick={()=>pick(a.id)}>
          <td><button>#{a.id}</button></td><td>{a.strategy}</td><td>{money(a.cash)}</td><td>{money(a.reserved)}</td>
          <td title={'Reserved '+a.held.join('/')}>{a.inventory.join('/')}</td><td>{a.orders}</td><td>{a.fills}</td>
          <td>{rate(a.rejects,a.orders)}</td><td className={color(a.realized)}>{money(a.realized)}</td>
          <td className={color(a.unrealized)}>{money(a.unrealized)}</td><td>{money(a.equity)}</td>
          <td>{a.drawdown===null?'—':money(a.drawdown)+'%'}</td></tr>)}</tbody>
      </table>{idle&&<center>Prepare to step manually or start a paced simulation.</center>}</div>
    </section>
    <div className="observations">
      <section><h3>Market state <small>TICKS · LOTS</small></h3><table>{head('Symbol|Last|Spread|Bid|Ask|σ ΔP')}
        <tbody>{lab.markets.map(m=><tr key={m.symbol}><td>{m.symbol}</td><td>{m.last??'—'}</td><td>{m.spread??'—'}</td>
          <td className="green">{m.bid}</td><td className="red">{m.ask}</td><td>{money(m.sigma)}</td></tr>)}</tbody></table></section>
      <section><h3>Activity <small>PRICE IN TICKS</small></h3><div className="scroll"><table>{head('Step|ID|Symbol|Order|Outcome')}
        <tbody>{lab.logs.slice().reverse().map(r=><tr key={r.sequence} title={'#'+r.sequence+' · '+r.fills+' fills'}>
          <td>{r.step}</td><td>{r.id}</td><td>{r.symbol}</td><td>{r.action}</td><td title={r.result}>{outcome(r.result)}</td></tr>)}</tbody></table>
          {!lab.logs.length&&<center>No agent commands yet</center>}</div></section>
    </div>
  </main>
})
