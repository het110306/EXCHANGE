import {start} from './launch.mjs'
import {defaults,empty,merge,result} from './research.ts'
import {createWriteStream,readFileSync} from 'node:fs'
import {createGzip} from 'node:zlib'
import {once} from 'node:events'
import {finished} from 'node:stream/promises'
const plans=process.argv[2]&&process.argv[2]!=='-'?JSON.parse(readFileSync(process.argv[2],'utf8')):[
  {name:'A',scenario:'Withdrawal',intensity:90},
  {name:'B',scenario:'Breaker'},
  ...[30,90].flatMap(intensity=>[3,8].map(skew=>({name:'C'+intensity+'k'+skew,scenario:'Withdrawal',intensity,control_skew:0,skew})))
]
if(!Array.isArray(plans)||plans.length===0||plans.length>100||plans.some(({name,seeds=30})=>
  !name||!Number.isInteger(seeds)||seeds<1||seeds>1000))throw Error('Expected 1–100 named designs, 1–1000 seeds each')
const {url,keys,close}=await start(true)
const out=createGzip()
const dest=out.pipe(createWriteStream(process.argv[3]||'../research/runs.jsonl.gz'))
try{
  for(const {name,seeds=30,...params} of plans){
    console.time(name)
    for(let seed=1;seed<=seeds;seed++){
      const design={...defaults,...params,seed}
      const id=crypto.randomUUID()
      let arms=[empty(),empty()]
      while(arms[0].rows.length<design.baseline+design.shock+design.recovery){
        const offset=arms[0].rows.length
        const res=await fetch(url+'v1/experiment',{method:'POST',headers:{Authorization:'Bearer '+keys[0],'Content-Type':'application/json'},
          body:JSON.stringify({id,offset,design:offset?undefined:design})})
        if(!res.ok)throw Error(await res.text())
        const parts=await res.json()
        arms=arms.map((arm,i)=>merge(arm,parts[i]))
      }
      const line={name,design,arms,results:arms.map(a=>result(a,design))}
      if(!out.write(JSON.stringify(line)+'\n'))await once(out,'drain')
    }
    console.timeEnd(name)
  }
}finally{close();out.end();await finished(dest)}
