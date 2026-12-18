import {api} from './feed'
// Fixed finite tape. No pricing decisions depend on market state.
export async function seed(keys:string[], progress:(n:number)=>void){
  let x=1977, id=0
  const rand=(n:number)=>Math.floor(((x=Math.imul(1664525,x)+1013904223>>>0)/4294967296)*n)
  for(const [i,symbol] of ['ALPHA','BETA','GAMMA'].entries()){
    let p=[430,82,530][i]
    async function post(owner:number,side:string,lots:number,ticks:number){
      const ack=await api(keys[owner],'orders',{kind:'limit',symbol,request_id:'seed-'+(++id),side,lots:String(lots),ticks:String(ticks)})
      if(ack.sequence!==String(id)||ack.error)throw Error('Demo interrupted · restart empty session')
      if(id%40===0)progress(id)
    }
    let q=1
    for(let j=0;j< (i?120:400);j++){
      p+=rand(7)-3+(j%100<58?1:-1)
      if(j%2===0)q=1+rand(3)
      await post(1-j%2,'sell',q,p)
      await post(j%2,'buy',q,p)
    }
    await post(1,'sell',9,p)
    await post(0,'buy',9,p)
    const base=id
    for(let j=1;j<=7;j++){
      await post(0,'buy',1+rand(2),p-j)
      await post(1,'sell',j%3===1?2:1,p+j)
    }
    // Rotate resting quotes through cancellations, preserving total inventory.
    if(i===0){
      const live=Array.from({length:14},(_,j)=>base+j+1)
      for(let n=0;n<80;n++){
        const j=(n*9+Math.floor(n/14)*2)%14,owner=j%2
        const ack=await api(keys[owner],'cancellations',{symbol,order_id:String(live[j]),request_id:'seed-'+(++id)})
        if(ack.status!=='cancelled'||ack.sequence!==String(id))throw Error('Demo cancellation failed')
        const d=Math.floor(j/2)+1
        const q=owner?(d%3===1?2:1):1+((n*3+Math.floor(n/7))%2)
        await post(owner,owner?'sell':'buy',q,p+(owner?d:-d))
        live[j]=id
      }
    }
  }
}
