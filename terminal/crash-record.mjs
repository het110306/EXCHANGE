// node crash-record.mjs [OUTPUT [SEED]]. The default output is the published hero recording.
import {writeFileSync,mkdirSync} from 'node:fs'
import {build,commit,gateway,design,deep,outcomes,total} from './crash-run.mjs'
const hero='public/crash/seed-1.json'
const [path=hero,seed='1']=process.argv.slice(2)
const source=commit()
if(source.dirty&&path===hero)throw Error('Commit first. The recording stores the hash of the code that made it.')
build()
const first=1401
const g=await gateway()
try{
  const started=performance.now()
  const arms=await g.pair('Crash',+seed,true)
  const seconds=((performance.now()-started)/1000).toFixed(2)
  const d=design('Crash',+seed)
  const changes=(now,old)=>{
    const a=new Map(old),b=new Map(now)
    return [...now.filter(([p,q])=>a.get(p)!==q),...old.filter(([p])=>!b.has(p)).map(([p])=>[p,0])]
  }
  const head={format:'exchange-crash-1',commit:source.hash+(source.dirty?'-dirty':''),design:d,deep,
    profile:{cash_paise:'50000000',units:4000,ladder_levels:48},tick_paise:5,first_turn:first,
    shock:[d.baseline+1,d.baseline+d.shock],
    turn_fields:['last','bidLots','askLots','spread','bidChanges','askChanges','fills','requested','filled']}
  const text=arms.map((a,i)=>{
    const start=a.rows[first-2].levels
    const turns=a.rows.slice(first-1).map((r,j)=>{
      const old=a.rows[first-2+j].levels
      // Fills belong to the acting asset. Only ALPHA is drawn.
      const fills=r.asset===0?r.fills.map(([p,q,,buy])=>[p,q,buy?1:0]):[]
      return JSON.stringify([...r.books[0],changes(r.levels[0],old[0]),changes(r.levels[1],old[1]),fills,...r.forced])
    })
    const arm={name:['Selling, makers stay','Selling, makers gone'][i],start:{bids:start[0],asks:start[1]},
      events:a.events,result:outcomes(a,d)}
    return JSON.stringify(arm).slice(0,-1)+',"turns":[\n'+turns.join(',\n')+'\n]}'
  })
  mkdirSync('public/crash',{recursive:true})
  writeFileSync(path,JSON.stringify(head).slice(0,-1)+',"arms":[\n'+text.join(',\n')+'\n]}\n')
  console.log('Saved',path,'·',total,'turns per arm ·',seconds,'s for the pair')
  console.log(arms.map(a=>outcomes(a,d)))
}finally{g.close()}
