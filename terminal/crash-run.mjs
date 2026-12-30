// Shared by the recorder and the study. One private gateway per caller, no web server.
import {spawn,spawnSync} from 'node:child_process'
import {randomBytes} from 'node:crypto'
import {homedir} from 'node:os'
import {defaults,empty,merge,analyze} from './research.ts'

export const windows={baseline:2000,shock:200,recovery:600}
export const deep={withdraw:90}
export const total=windows.baseline+windows.shock+windows.recovery
export const design=(scenario,seed)=>({...defaults,...windows,scenario,seed,intensity:65,skew:3})

export function build(){
  // A recording must come from the checked-out source, never from a stale binary.
  const env={...process.env,PATH:process.env.PATH+':'+homedir()+'/.cargo/bin'}
  const r=spawnSync('cargo',['build','--release','--locked','--offline','--manifest-path','../gateway/Cargo.toml'],{env,stdio:'inherit'})
  if(r.status!==0)throw Error('Gateway build failed')
}
export function commit(){
  const git=(...args)=>spawnSync('git',args,{encoding:'utf8'}).stdout.trim()
  return {hash:git('rev-parse','HEAD'),dirty:git('status','--porcelain')!==''}
}
export async function gateway(){
  const keys=[0,1].map(()=>randomBytes(24).toString('hex'))
  const rust=spawn('../gateway/target/release/gateway',['--lab','--port','0'],
    {env:{...process.env,EXCHANGE_TOKEN_1:keys[0],EXCHANGE_TOKEN_2:keys[1]},stdio:['ignore','pipe','inherit']})
  process.on('exit',()=>rust.kill())
  const address=await new Promise((ok,no)=>{
    rust.once('error',no)
    rust.once('exit',()=>no(Error('Gateway failed')))
    rust.stdout.once('data',line=>ok(String(line).trim().split(' ').at(-1)))
  })
  return {close:()=>rust.kill(),async pair(scenario,seed,levels=false){
    const d=design(scenario,seed),id=crypto.randomUUID()
    let arms=[empty(),empty()]
    for(let offset=0;offset<total;offset+=100){
      const res=await fetch('http://'+address+'/v1/experiment',{method:'POST',
        headers:{Authorization:'Bearer '+keys[0],'Content-Type':'application/json'},
        body:JSON.stringify({id,offset,...offset?{}:{design:d,deep:{...deep,levels}}})})
      if(!res.ok)throw Error(await res.text())
      const parts=await res.json()
      arms=arms.map((a,i)=>merge(a,parts[i]))
    }
    return arms
  }}
}
// Outcomes defined in docs/crash/PLAN.md, sections 1 and 12.
export function outcomes(arm,d){
  const {metrics:m,path}=analyze(arm,{...d,deep}).markets[0]
  const from=d.baseline,to=from+d.shock
  const during=arm.rows.slice(from,to)
  let requested=0,filled=0,low=null,edge=null,reached=false
  during.forEach((r,i)=>{
    requested+=r.forced[0];filled+=r.forced[1]
    const lowest=arm.rows[from+i-1].edge
    if(r.asset===0)for(const [p] of r.fills){
      if(low===null||p<low){low=p;edge=lowest}
      reached||=p<=lowest
    }
  })
  const draws=path.slice(from,to).flatMap(p=>p.draw===null?[]:[p.draw])
  const later=arm.rows.slice(from).flatMap(r=>r.asset===0?r.fills.map(f=>f[0]):[])
  return {reference:arm.rows[from-1].books[0][0],drawdown:m.drawdown,shockDrawdown:draws.length?Math.max(...draws):null,
    shockBid:m.shockBid,requested,filled,unfilled:requested?100*(1-filled/requested):null,
    noBid:during.filter(r=>r.books[0][1]===0).length,
    lowest:low,edge,reached,lowestOverall:later.length?Math.min(...later):null,
    recovery:m.recovery,recoveryStatus:m.recoveryStatus}
}
