import {useState,useEffect} from 'react'
import type {Feed,Snapshot,Trade} from './wire'
import {apply,type State} from './model'

export async function api(token:string,path:string,body?:object){
  const res=await fetch('/v1/'+path,{headers:{Authorization:'Bearer '+token,'Content-Type':'application/json'},
    method:body?'POST':'GET',body:JSON.stringify(body),signal:AbortSignal.timeout(10000)})
  const data=await res.json()
  if(res.status>=500)throw Error('Gateway unavailable')
  return data
}
async function hydrate(s:Snapshot,token:string):Promise<State>{
  const ticks:State['ticks']={}, tape:State['tape']={}, samples:State['samples']={}
  for(const i of (await api(token,'instruments')).instruments)ticks[i.symbol]=BigInt(i.tick_paise)
  await Promise.all(s.books.map(async b=>{
    const k=b.symbol, rows:Trade[]=[], total=BigInt(b.stats.trade_count)
    while(BigInt(rows.length)<total){
      const page=await api(token,'trades/'+k+'?limit=500&offset='+rows.length)
      if(!page.trades.length)throw Error('Missing history')
      for(const trade of page.trades)if(BigInt(rows.length)<total)rows.push(trade)
    }
    tape[k]=rows
    samples[k]=[{seq:s.sequence,book:b}]
  }))
  return {...s,ticks,tape,samples}
}

export function useFeed(token:string){
  const [state,set]=useState<State>(),[status,report]=useState('Connecting')
  const [health,monitor]=useState<Record<string,string>>()
  useEffect(()=>{
    let stopped=false, retry=250, timer:number, socket:WebSocket, frame=0
    function connect(){
      const ws=socket=new WebSocket('ws://'+location.host+'/v1/ws')
      let current:State|undefined, chain=Promise.resolve(), denied=false, pending=0
      const fail=()=>{report('Stale · reconnecting');ws.close()}
      const timeout=setTimeout(()=>{if(!current)ws.close()},15000)
      ws.onopen=()=>ws.send(JSON.stringify({token}))
      ws.onmessage=e=>{
        // Limit deltas retained while hydrating a slow snapshot.
        if(stopped||ws!==socket||ws.readyState!==1)return
        if(pending>=512){fail();return}
        pending++
        chain=chain.then(async()=>{
          if(stopped||ws!==socket||ws.readyState!==1)return
          const f:Feed=JSON.parse(e.data)
          if('error'in f){
            denied=f.error.code==='Unauthorized'
            ws.close()
            return
          }
          if(f.type==='gap')throw Error('Gap')
          if(f.type==='snapshot'){
            report('Loading history')
            current=await hydrate(f,token)
          }else current=apply(current!,f)
          if(stopped||ws!==socket||ws.readyState!==1)return
          retry=250
          if(!frame)frame=requestAnimationFrame(()=>{
            frame=0
            if(ws===socket&&ws.readyState===1){set(current); report('Synced')}
          })
        }).catch(()=>{if(!stopped&&socket===ws)fail()}).finally(()=>{pending--})
      }
      ws.onclose=()=>{
        clearTimeout(timeout)
        if(stopped||ws!==socket)return
        // Background tabs may still hold the previous socket's queued paint.
        cancelAnimationFrame(frame)
        frame=0
        report(denied?'Unauthorized':'Stale · reconnecting')
        if(!denied)timer=window.setTimeout(connect,retry=Math.min(5000,retry*2))
      }
    }
    let polling=false
    async function poll(){
      if(polling)return
      polling=true
      try{
        const h=await api(token,'health')
        if(!stopped)monitor(h.status==='ok'?h:undefined)
      }catch{if(!stopped)monitor(undefined)}finally{polling=false}
    }
    connect();poll()
    const interval=setInterval(poll,2000)
    return ()=>{stopped=true;socket.close();clearInterval(interval);clearTimeout(timer);cancelAnimationFrame(frame)}
  },[token])
  return {state,status,health}
}
