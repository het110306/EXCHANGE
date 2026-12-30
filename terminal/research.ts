// Numeric book observations are bounded by 4,020 units and u32 ticks (200,020 in deep-book runs).
// Monetary amounts stay decimal strings. Ratios and statistics are estimates.
export const scenarios=['Flash','Withdrawal','Panic','Fundamental','Contagion','Breaker']
export const symbols=['ALPHA','BETA','GAMMA']
export const families=['Maker','Momentum','Reversion','Noise','Fundamental','Taker']
export const defaults={seed:1977,scenario:'Breaker',counts:[15,5,5,10,5,10],baseline:500,shock:200,recovery:600,
  intensity:65,threshold:60,halt:50,skew:3,control_skew:null as number|null}
export type Design=typeof defaults
type Book=[number|null,number,number,number|null]
type Row={books:Book[],equity:string|null,asset:number,fills:[number,number,number,boolean][],orders:number,rejects:number,blocked:number}
type Trader={family:number,id:number,inventory:number[],realized:string,unrealized:string|null,drawdown:number|null,orders:number,rejects:number}
export type Arm={rows:Row[],agents:Trader[],events:[number,string][]}
export function empty():Arm{return {rows:[],agents:[],events:[]}}
export function merge(a:Arm,b:Arm):Arm{return {rows:a.rows.concat(b.rows),events:a.events.concat(b.events),agents:b.agents}}
const sum=(xs:number[])=>xs.reduce((s,x)=>s+x,0)
function mean(xs:(number|null)[]){
  const values=xs.filter(x=>x!==null)
  return values.length?sum(values)/values.length:null
}
function correlation(pairs:number[][]){
  if(pairs.length<3)return null
  const x=pairs.map(p=>p[0]),y=pairs.map(p=>p[1])
  if(x.every(v=>v===x[0])||y.every(v=>v===y[0]))return null
  const a=mean(x)!,b=mean(y)!
  return sum(pairs.map(([u,v])=>(u-a)*(v-b)))/Math.sqrt(sum(x.map(u=>(u-a)**2))*sum(y.map(v=>(v-b)**2)))
}
export function analyze(a:Arm,d:Design&{deep?:object}){
  const opening=d.deep?4000:40
  const base=a.rows.slice(0,d.baseline),post=a.rows.slice(d.baseline)
  const returns:(number|null)[][]=[]
  for(let i=20;i<=post.length;i+=20){
    const from=i===20?base.at(-1)!:post[i-21]
    returns.push(post[i-1].books.map(([p],j)=>{
      const q=from.books[j][0]
      return p&&q?Math.log(p/q):null
    }))
  }
  const corr=symbols.map((_,i)=>symbols.map((_,j)=>correlation(returns.flatMap(r=>
    r[i]===null||r[j]===null?[]:[[r[i]!,r[j]!]]))))
  let high=0,portfolioDD:number|null=null,marked=0
  for(const r of [base.at(-1),...post]){
    if(r?.equity==null)continue
    const e=Number(r.equity) // active system equity is below 3e14 paise
    high=Math.max(high,e)
    if(++marked>=2&&high)portfolioDD=Math.max(portfolioDD??0,100*(high-e)/high)
  }
  const markets=symbols.map((symbol,k)=>{
    const depth=(rows:Row[])=>mean(rows.map(r=>r.books[k][1]))
    const spread=(rows:Row[])=>mean(rows.map(r=>r.books[k][3]))
    const during=post.slice(0,d.shock)
    const b=depth(base),m=depth(during),s=spread(base),t=spread(during)
    const ref=base.at(-1)?.books[k][0]??null
    let peak=ref,last=ref,dd:number|null=null,sq=0,n=0,volume=0,cost=0,orders=0,rejects=0,blocked=0
    let fell=false,recovery:number|null=null
    const path=a.rows.map((r,i)=>{
      const [price,bid]=r.books[k]
      if(i>=d.baseline&&r.asset===k){
        orders+=r.orders;rejects+=r.rejects;blocked+=r.blocked
        for(const [p,q,touch,buy] of r.fills){
          if(last!==null){
            sq+=Math.log(p/last)**2;n++
            dd=Math.max(dd??0,100*(peak!-p)/peak!)
          }
          peak=Math.max(peak??p,p);last=p
          cost+=(buy?p-touch:touch-p)*q;volume+=q
          if(ref!==null){
            if(i<d.baseline+d.shock&&p<ref)fell=true
            if(i>=d.baseline+d.shock&&fell&&p>=ref&&recovery===null)recovery=i+1-d.baseline-d.shock
          }
        }
      }
      const draw=i>=d.baseline&&dd!==null?100*(peak!-last!)/peak!:null
      return {price,bid,draw}
    })
    const recoveryStatus=post.length<=d.shock||ref===null||!during.some(r=>r.asset===k&&r.fills.length)?'unknown':
      !fell?'no fall':recovery===null?'censored':'recovered'
    const metrics={drawdown:dd,volatility:n?100*Math.sqrt(sq):null,baselineBid:b,shockBid:m,
      depletion:b&&m!==null?100*(1-m/b):null,spreadExpansion:s!==null&&t!==null?t-s:null,
      twoSided:during.length?100*during.filter(r=>r.books[k][3]!==null).length/during.length:null,
      slippage:volume?cost/volume:null,recovery,recoveryStatus,volume:post.length?volume:null,
      rejection:orders?100*rejects/orders:null,blocked:post.length?blocked:null}
    return {symbol,metrics,path}
  })
  const groups=families.map((family,i)=>{
    const members=a.agents.filter(t=>t.family===i)
    const pnl=members.length&&members.every(t=>t.unrealized!==null)?
      String(members.reduce((v,t)=>v+BigInt(t.realized)+BigInt(t.unrealized!),0n)):null
    const exposure=members.length?sum(members.map(t=>sum(t.inventory.map(x=>Math.abs(x-opening))))):null
    return {family,pnl,exposure}
  })
  return {corr,portfolioDD,markets,groups}
}
export function result(arm:Arm,d:Design){
  const r=analyze(arm,d)
  return {...r,markets:r.markets.map(m=>m.metrics)}
}
// Long form preserves nested arrays, nulls and string-valued money without rounding.
export function csv(data:object){
  const lines=['path,json_value']
  function walk(x:unknown,path:string){
    if(x&&typeof x==='object'&&Object.keys(x).length){
      for(const [k,v] of Object.entries(x))walk(v,path+'/'+k)
    }else lines.push(path+',"'+JSON.stringify(x).replaceAll('"','""')+'"')
  }
  walk(data,'')
  return lines.join('\n')+'\n'
}
