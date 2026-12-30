// Rebuilds the recorded ALPHA book turn by turn. Nothing here creates or smooths depth.
type Level=[number,number]
export type Fill={turn:number,price:number,lots:number,buy:boolean}
type Turn=[number|null,number,number,number|null,Level[],Level[],[number,number,0|1][],number,number]
type Raw={format:string,commit:string,design:{seed:number},tick_paise:number,first_turn:number,shock:[number,number],
  arms:{name:string,start:{bids:Level[],asks:Level[]},turns:Turn[],events:[number,string][],result:Record<string,number|null>}[]}
export type Moment={last:number,bids:number,asks:number,
  // Largest fall so far since the last price before the shock, as in research.ts. Null before it.
  fall:number|null,requested:number,filled:number,
  // Turn of the latest trade, and the turn the bids ran out if there are none.
  traded:number,emptied:number|null}
export type Recording=Awaited<ReturnType<typeof load>>

export async function load(url:string){
  const response=await fetch(url)
  if(!response.ok)throw Error('Recording missing')
  const raw=await response.json() as Raw
  if(raw.format!=='exchange-crash-1')throw Error('Unknown recording format')
  // One range for both arms, from every occupied level and trade.
  let low=Infinity,high=0,peak=0
  for(const a of raw.arms){
    const see=([p,q]:Level)=>{if(q){low=Math.min(low,p);high=Math.max(high,p);peak=Math.max(peak,q)}}
    a.start.bids.forEach(see);a.start.asks.forEach(see)
    for(const t of a.turns){t[4].forEach(see);t[5].forEach(see);t[6].forEach(f=>see([f[0],1]))}
  }
  low=Math.floor(low/10)*10;high=Math.ceil(high/10)*10
  const width=high-low+1
  const arms=raw.arms.map(a=>{
    const n=a.turns.length
    // Per price and turn: bid lots, ask lots, and how much each changed on that turn.
    const cells=new Float32Array(width*n*4)
    const books=[new Map(a.start.bids),new Map(a.start.asks)]
    const fills:Fill[]=[],path:Moment[]=[]
    let last=a.turns.find(t=>t[0]!==null)![0]!
    let peak=0,fall:number|null=null,requested=0,filled=0,traded=0,emptied:number|null=null
    a.turns.forEach((t,i)=>{
      const turn=raw.first_turn+i
      books.forEach((book,side)=>{
        for(const [p,q] of t[side?5:4]){
          cells[(i*width+p-low)*4+2+side]=Math.abs(q-(book.get(p)??0))
          if(q)book.set(p,q);else book.delete(p)
        }
        let sum=0
        for(const [p,q] of book){cells[(i*width+p-low)*4+side]=q;sum+=q}
        if(sum!==t[1+side])throw Error('Depth does not match the engine total at turn '+turn)
      })
      last=t[0]??last
      if(turn===raw.shock[0]-1)peak=last
      if(turn>=raw.shock[0])for(const [price] of t[6]){
        peak=Math.max(peak,price)
        fall=Math.max(fall??0,100*(peak-price)/peak)
      }
      if(t[6].length)traded=turn
      emptied=t[1]?null:emptied??turn
      requested+=t[7];filled+=t[8]
      path.push({last,bids:t[1],asks:t[2],fall,requested,filled,traded,emptied})
      for(const [price,lots,buy] of t[6])fills.push({turn,price,lots,buy:buy===1})
    })
    if(Math.abs((fall??0)-a.result.drawdown!)>1e-9||requested!==a.result.requested||filled!==a.result.filled)
      throw Error('Recording does not match its own result')
    return {name:a.name,cells,fills,path,result:a.result}
  })
  return {seed:raw.design.seed,commit:raw.commit,paise:raw.tick_paise,first:raw.first_turn,count:raw.arms[0].turns.length,shock:raw.shock,low,high,width,peak,arms}
}
