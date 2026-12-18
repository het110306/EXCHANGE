import {useEffect,useMemo,useRef,useState} from 'react'
import * as ec from 'echarts/core'
import {MarkAreaComponent} from 'echarts/components'
import {api} from './feed'
import {money} from './model'
import {defaults,empty,merge,scenarios,symbols,families,analyze,csv,result,type Design} from './research'
import './crisis.css'
ec.use([MarkAreaComponent])

const names=['Flash selling','Maker withdrawal','Correlated panic','Valuation cut','Capital contagion','Circuit breaker']
const hints=['Non-makers sweep ALPHA bids.','ALPHA makers withdraw and suspend quotes.','All families face a common sell signal.','Fundamental traders cut ALPHA valuations.','ALPHA losses trigger cash calls on other assets.','Both arms face flash selling. Only treatment halts.']
const fmt=(v:number|null)=>v===null?'—':v.toFixed(2)
type Analysis=ReturnType<typeof analyze>
const ink=['#8fbdf0','#ffad32']

function Paths({runs,k,d}:{runs:Analysis[],k:number,d:Design}){
  const ref=useRef<HTMLDivElement>(null)
  useEffect(()=>{
    const chart=ec.init(ref.current!)
    const watch=new ResizeObserver(()=>chart.resize())
    watch.observe(ref.current!)
    const tracks=['price','bid','draw'] as const
    const axisLabel={color:'#abb1bb',fontFamily:'monospace',fontSize:10}
    const axis={axisLabel,axisTick:{show:false},axisLine:{show:false},splitLine:{lineStyle:{color:'#242424'}}}
    const n=runs[0].markets[k].path.length
    chart.setOption({animation:false,
      tooltip:{trigger:'axis',confine:true,backgroundColor:'#111',borderColor:'#555',textStyle:{color:'#eee',fontSize:12}},
      axisPointer:{link:[{xAxisIndex:'all'}]},
      grid:tracks.map((_,i)=>({left:48,right:22,top:[9,45,77][i]+'%',height:[27,23,16][i]+'%'})),
      xAxis:tracks.map((_,i)=>({...axis,gridIndex:i,type:'value',min:1,max:Math.max(2,n),axisLabel:{...axisLabel,show:i===2,hideOverlap:true}})),
      yAxis:tracks.map((_,i)=>({...axis,gridIndex:i,type:'value',scale:i===0,splitNumber:3,
        axisLabel:{...axisLabel,hideOverlap:true,formatter:(v:number)=>String(+v.toFixed(2))}})),
      series:tracks.flatMap((key,i)=>runs.map((r,j)=>({
        type:'line',name:j?'Treatment':'Control',xAxisIndex:i,yAxisIndex:i,showSymbol:false,
        lineStyle:{width:1.4},color:ink[j],step:'end',
        markArea:j||n<=d.baseline?undefined:{silent:true,itemStyle:{color:'rgba(244,149,26,.095)'},
          data:[[{xAxis:d.baseline+1},{xAxis:Math.min(n,d.baseline+d.shock)}]]},
        data:r.markets[k].path.map((v,t)=>[t+1,v[key]])
      })))
    })
    return ()=>{watch.disconnect();chart.dispose()}
  },[runs,k,d])
  return <div className="paths"><div ref={ref} className="canvas"/>
    {['Last · ticks','Bid liquidity · lots','Drawdown · %'].map((v,i)=><label key={v} style={{top:[2,38,70][i]+'%'}}>{v}</label>)}
  </div>
}

function Stats({runs,k}:{runs:Analysis[],k:number}){
  const rows=runs.map(r=>{
    const m=r.markets[k].metrics
    return [fmt(m.drawdown),fmt(r.portfolioDD),fmt(m.volatility),fmt(m.shockBid),fmt(m.depletion),fmt(m.spreadExpansion),
      fmt(m.twoSided),fmt(m.slippage),m.volume??'—',fmt(m.rejection),m.blocked??'—',m.recovery??(m.recoveryStatus==='unknown'?'—':m.recoveryStatus)]
  })
  return <section><h3>{symbols[k]} · Statistics<small>PAIRED</small></h3><table><thead><tr><th>Metric</th><th>Control</th><th>Treat</th></tr></thead>
    <tbody>{['Max price DD %','Portfolio DD %','Realized vol %','Shock bid lots','Bid depletion %','Δ spread ticks','Two-sided %','Slip ticks','Volume lots','Reject %','Halt blocks','Recovery turns'].map((v,i)=>
      <tr key={v}><td>{v}</td><td>{rows[0][i]}</td><td>{rows[1][i]}</td></tr>)}</tbody></table></section>
}

function Matrix({runs}:{runs:Analysis[]}){
  const [arm,set]=useState(1)
  return <section><h3>Return corr. · 20 turns<select aria-label="Correlation arm" value={arm} onChange={e=>set(+e.target.value)}><option value={0}>Control</option><option value={1}>Treatment</option></select></h3>
    <table className="matrix"><thead><tr><th/>{symbols.map(s=><th key={s}>{s}</th>)}</tr></thead>
      <tbody>{runs[arm].corr.map((r,i)=><tr key={i}><td>{symbols[i]}</td>{r.map((v,j)=><td key={j} style={{background:v===null?'none':'rgba('+(v<0?'89,158,255,':'255,164,28,')+(Math.abs(v)*.46+.04)+')'}}>{fmt(v)}</td>)}</tr>)}</tbody></table>
  </section>
}

export function Crisis({token,visible}:{token:string,visible:boolean}){
  const [d,set]=useState(defaults),[k,pick]=useState(0)
  const [arms,update]=useState([empty(),empty()])
  const [mode,status]=useState('Ready'),[error,warn]=useState('')
  const id=useRef(''),pending=useRef<Promise<unknown>|null>(null)
  const n=arms[0].rows.length,total=d.baseline+d.shock+d.recovery
  const running=mode==='Running',idle=mode==='Ready',paused=mode==='Paused'
  const runs=useMemo(()=>arms.map(a=>analyze(a,d)),[arms,d])
  const index=scenarios.indexOf(d.scenario)
  const population=d.counts.reduce((x,y)=>x+y,0)
  const valid=population>=1&&population<=100&&total<=10000
  useEffect(()=>{
    if(!running)return
    const timer=setTimeout(async()=>{
      if(pending.current)return
      try{
        const parts=await (pending.current=api(token,'experiment',{id:id.current,offset:n,design:n?undefined:d}))
        if(parts.error)throw Error(parts.error.code)
        const next=arms.map((a,i)=>merge(a,parts[i]))
        update(next)
        if(next[0].rows.length===total)status('Complete')
      }catch(e){warn(String(e));status('Error')}
      finally{pending.current=null}
    },150)
    return ()=>clearTimeout(timer)
  },[running,n,token,arms,d,total])
  async function clear(reset:boolean){

    status('Clearing')
    try{
      await pending.current?.catch(()=>{})
      const r=await api(token,'experiment',{id:id.current,offset:n,reset:true})
      if(r.error&&r.error.code!=='DifferentRun')throw Error(r.error.code)
      if(reset)update([empty(),empty()])
      warn('');status(reset?'Ready':'Stopped')
    }catch(e){warn(String(e));status('Error')}

  }
  function download(kind:string){
    const data={design:d,mode,arms,results:arms.map(a=>result(a,d))}
    const link=document.createElement('a')
    link.href=URL.createObjectURL(new Blob([kind==='csv'?csv(data):JSON.stringify(data)]))
    link.download=d.scenario+'-'+d.seed+'.'+kind
    link.click()
    setTimeout(()=>URL.revokeObjectURL(link.href),1000)
  }
  if(!visible)return null
  const field=(key:keyof Design,label:string,max=10000,min=1)=><label>{label}<input type="number" value={String(d[key])} min={min} max={max} onChange={e=>set({...d,[key]:Number(e.target.value)})}/></label>
  return <main className="crisis">
    <div className="simbar"><em>LAB　/　ISOLATED PAIR</em><b>{mode}</b><span>{n} / {total}</span>
      <button disabled={!idle||!valid} form="design">Start</button>
      <button disabled={!running&&!paused} onClick={()=>status(paused?'Running':'Paused')}>{paused?'Resume':'Pause'}</button>
      <button disabled={!running&&!paused} onClick={()=>clear(false)}>Stop</button>
      <button disabled={running||idle||mode==='Clearing'} onClick={()=>clear(true)}>Reset</button>
      <small>{error||(!valid?'Check population and horizon':n===0?'Awaiting run':n<=d.baseline?'Baseline':n<=d.baseline+d.shock?'Shock':'Recovery')}</small>
      {['json','csv'].map(v=><button key={v} disabled={!n||running} onClick={()=>download(v)}>{v.toUpperCase()} ↓</button>)}
    </div>
    <section className="design"><h3>Experiment design</h3>
      <form id="design" onSubmit={e=>{e.preventDefault();if(valid&&idle){id.current=crypto.randomUUID();status('Running')}}}>
        <fieldset disabled={!idle}>
          <select aria-label="Scenario" value={d.scenario} onChange={e=>set({...d,scenario:e.target.value})}>{scenarios.map((v,j)=><option key={v} value={v}>0{j+1}　{names[j]}</option>)}</select>
          <p>{d.control_skew===0?'Same scenario in both arms. Control quotes without skew.':hints[index]}</p>
          {field('seed','Seed',4294967295,0)}
          {field('baseline','Baseline')}{field('shock','Shock')}{field('recovery','Recovery')}
          {field('intensity','Intensity %',100)}
          {index===5&&<>{field('threshold','Trigger bp')}{field('halt','Halt turns')}</>}
          {field('skew','Maker skew',20,0)}
          <label>Control<select aria-label="Control policy" value={d.control_skew??'off'} onChange={e=>set({...d,control_skew:e.target.value==='off'?null:0})}>
            <option value="off">{index===5?'No halt':'No shock'}</option><option value="0">Skew 0</option></select></label>
          <h3>Population<small>{population} / 100</small></h3>
          <div>{[10,50,100].map(x=><button type="button" key={x} onClick={()=>set({...d,counts:defaults.counts.map(c=>c*x/50)})}>{x}</button>)}</div>
          {families.map((v,i)=><label key={v}>{v}<input type="number" min={0} max={100} value={d.counts[i]} onChange={e=>set({...d,counts:d.counts.map((c,j)=>j===i?+e.target.value:c)})}/></label>)}
        </fieldset>
      </form>
      <p>Paired seed · logical turns<br/>Shading marks the shock.<br/>— insufficient data</p>
    </section>
    <section className="evolution"><h3>Market path<select aria-label="Research instrument" value={k} onChange={e=>pick(+e.target.value)}>{symbols.map((s,i)=><option key={s} value={i}>{s}</option>)}</select>
      <small style={{color:ink[0]}}>━ Control</small><i style={{color:ink[1]}}>━ Treatment</i></h3>
      {n?<Paths runs={runs} d={d} k={k}/>:<center>Start a paired experiment to observe price discovery.</center>}</section>
    <div className="outcomes"><Stats runs={runs} k={k}/><Matrix runs={runs}/></div>
    <section><h3>Strategy attribution<small>FIFO · ALL ASSETS</small></h3>
      <table><thead><tr><th>Family</th><th>C P&amp;L ₹</th><th>T P&amp;L ₹</th><th>C |ΔQ|</th><th>T |ΔQ|</th></tr></thead>
        <tbody>{families.map((v,i)=><tr key={v}><td>{v}</td>{runs.map((r,j)=><td key={j}>{money(r.groups[i].pnl)}</td>)}{runs.map((r,j)=><td key={j}>{r.groups[i].exposure??'—'}</td>)}</tr>)}</tbody></table></section>
    <section><h3>Event timeline<small>TREATMENT</small></h3>
      <div className="scroll">{n>0&&<div>00001　Baseline</div>}{arms[1].events.map(([t,v],i)=><div key={i}>{String(t).padStart(5,'0')}　{v}</div>)}</div></section>
  </main>
}
