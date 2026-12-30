// node crash-study.mjs [OUTPUT [FIRST LAST]]. Four cases per seed, from two deep pairs.
import {createHash} from 'node:crypto'
import {writeFileSync} from 'node:fs'
import {gzipSync} from 'node:zlib'
import {build,commit,gateway,design,outcomes,windows} from './crash-run.mjs'
const main='../research/crash.jsonl.gz'
const [path=main,first='1',last='30']=process.argv.slice(2)
const source=commit()
if(source.dirty&&path===main)throw Error('Commit first. The study stores the hash of the code that made it.')
build()
const seeds=Array.from({length:last-first+1},(_,i)=>+first+i),lines=[],times=[]
const cases=['neither','withdrawal','selling','both']
const digest=rows=>createHash('sha256').update(JSON.stringify(rows)).digest('hex')
const queue=[...seeds]
// Independent processes. Results are keyed by seed, so scheduling cannot affect them.
await Promise.all(Array.from({length:6},async()=>{
  const g=await gateway()
  try{
    for(let seed;(seed=queue.shift())!==undefined;){
      const arms=[]
      for(const s of ['Withdrawal','Crash']){
        const t=performance.now()
        arms.push(...await g.pair(s,seed))
        times.push((performance.now()-t)/1000)
      }
      const base=arms.map(a=>digest(a.rows.slice(0,windows.baseline)))
      if(base.some(h=>h!==base[0]))throw Error('Baselines differ, seed '+seed)
      const [w,c]=['Withdrawal','Crash'].map(s=>design(s,seed))
      lines[seed]=JSON.stringify({commit:source.hash+(source.dirty?'-dirty':''),seed,baseline_sha256:base,design:c,
        cases:Object.fromEntries(cases.map((name,i)=>[name,{
          // From the last baseline turn, which holds the pre-shock price.
          rows:arms[i].rows.slice(windows.baseline-1).map(r=>({books:r.books[0],fills:r.asset===0?r.fills:[],
            forced:r.forced,edge:r.edge})),
          outcomes:outcomes(arms[i],i<2?w:c)}]))})
    }
  }finally{g.close()}
}))
writeFileSync(path,gzipSync(seeds.map(s=>lines[s]+'\n').join(''),{level:9}))
times.sort((a,b)=>a-b)
console.log('Saved',path,'· all four baselines identical for',seeds.length,'seeds · median',
  times[times.length>>1].toFixed(2),'s per pair with six running at once')
