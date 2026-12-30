import {useEffect,useRef,useState} from 'react'
import {createRoot} from 'react-dom/client'
import summary from '../research/crash-summary.json'
import {load,type Recording} from './crash-data'
import {Landscape,VISIBLE,type View} from './crash-scene'
import './crash.css'

const PACE=12.5 // turns per second at 1x
// Automatic opening: makers stay from the first turn to just after the shock, then makers gone over the last pair.
const OPENING={from:1900,after:25,again:1970,to:2230}
const still=matchMedia('(prefers-reduced-motion: reduce)').matches
const count=(n:number)=>n.toLocaleString('en-IN')

/** Labels pinned to the front edge: fixed price marks, a height ruler, the latest price and the old book. */
class Marks{
  private ticks:{price:number,el:HTMLElement}[]=[]
  private price=document.createElement('span')
  private ghost=document.createElement('span')
  private ruler=document.createElement('span')
  // Highest point of the old bid outline, where its label hangs.
  private crest={price:0,lots:0}
  constructor(private root:HTMLElement,private data:Recording,private arm:number){
    root.replaceChildren()
    const row=(data.shock[0]-1-data.first)*data.width
    for(let k=0;k<data.width;k++){
      const lots=data.arms[1].cells[(row+k)*4]
      if(lots>this.crest.lots)this.crest={price:data.low+k,lots}
    }
    const add=(el:HTMLElement,name:string,text:string)=>{el.className=name;el.textContent=text;root.append(el);return el}
    for(let p=data.low;p<=data.high;p+=10)this.ticks.push({price:p,el:add(document.createElement('span'),'',this.rupees(p))})
    add(this.ruler,'ruler','').innerHTML='<i>100 lots<br>at front edge</i>'
    add(this.ghost,'ghost','Book before makers left')
    add(this.price,'price','')
  }
  rupees(ticks:number){return '₹'+(ticks*this.data.paise/100).toFixed(2)}
  update(view:Landscape,turn:number){
    const {clientWidth:w,clientHeight:h}=this.root
    const put=(el:HTMLElement,price:number,lots:number,shift:string,ahead=0,show=true)=>{
      const p=view.project(price,lots,ahead)
      const inside=show&&p.visible&&p.x>.01&&p.x<.99&&p.y>.1&&p.y<.905
      el.style.visibility=inside?'visible':'hidden'
      el.style.transform=`translate(${(p.x*w).toFixed(1)}px,${(p.y*h).toFixed(1)}px) ${shift}`
      return p
    }
    const now=this.data.arms[this.arm].path[Math.floor(turn)-this.data.first]
    for(const t of this.ticks)put(t.el,t.price,0,'translate(-50%,3px)',2.2,Math.abs(t.price-now.last)>3)
    this.price.textContent=this.rupees(now.last)
    this.price.style.opacity=now.bids?'1':'.55'
    const spot=put(this.price,now.last,0,'translate(-50%,2px)',2.2)
    this.price.dataset.x=spot.x.toFixed(4);this.price.dataset.y=spot.y.toFixed(4)
    // A fixed scale bar in the corner, clear of the book. Its length is 100 lots at the middle of the front edge.
    const aim=view.aim(turn),foot=view.project(aim,0),top=view.project(aim,100)
    this.ruler.style.height=Math.max(0,(foot.y-top.y)*h).toFixed(1)+'px'
    const [from,to]=this.data.shock,fade=(turn-(from+to)/2)/((to-from)/2)
    this.ghost.style.opacity=String(Math.min(1,Math.max(0,1-fade)))
    put(this.ghost,this.crest.price,this.crest.lots,'translate(-50%,-130%)',0,this.arm===1&&turn>=from&&turn<to)
  }
}

function Readout({data,arm,turn}:{data:Recording,arm:number,turn:number}){
  const p=data.arms[arm].path[turn-data.first]
  // A buyer can still lift the asks after the bids are gone. Then the price moved, and we say so.
  const moved=p.emptied!==null&&p.traded>p.emptied
  return <section className="info" aria-label={data.arms[arm].name}>
    <h2>{data.arms[arm].name}</h2>
    <dl>
      <div><dt>Last price</dt><dd>₹{(p.last*data.paise/100).toFixed(2)}</dd></div>
      <div><dt>Max fall so far</dt><dd data-testid="fall">{p.fall===null?'—':p.fall.toFixed(2)+'%'}</dd></div>
      <div><dt>Unfilled sales</dt><dd data-testid="unfilled">{p.requested?count(p.requested-p.filled):'—'}{p.requested>0&&<small>of {count(p.requested)} lots</small>}</dd></div>
      <div><dt>Bid lots</dt><dd data-testid="bids">{count(p.bids)}</dd></div>
    </dl>
    <div className="state">{p.bids===0&&<><b>NO BIDS</b>{moved?'last trade was a buyer paying the ask':'price stopped: nobody left to buy'}</>}</div>
  </section>
}

function Card({seed,close,replay}:{seed:number,close:()=>void,replay:()=>void}){
  const ref=useRef<HTMLDialogElement>(null)
  useEffect(()=>{ref.current!.showModal()},[])
  const {selling,withdrawal,both}=summary.cases
  const rows=([['Selling only',selling],['Makers leaving only',withdrawal],['Both',both]] as const).map(([k,v])=>[k,v.drawdown] as const)
  return <dialog ref={ref} onCancel={close} onClose={close}>
    <h2>It took both.</h2>
    <dl>{rows.map(([k,v])=><div key={k}><dt>{k}</dt><i style={{width:100*v/both.drawdown+'%'}}/><dd>{v.toFixed(2)}%</dd></div>)}</dl>
    <p>Average maximum price fall, {summary.seeds} simulated runs. This screen shows run {seed}.</p>
    <p>In this model, makers were made to leave.</p>
    <nav><button onClick={replay}>Replay</button><button onClick={close}>Explore the run</button></nav>
  </dialog>
}

function Crash(){
  const canvas=useRef<HTMLCanvasElement>(null),holders=useRef<(HTMLDivElement|null)[]>([])
  const scene=useRef<Landscape>(null)
  const query=useRef(new URLSearchParams(location.search)).current
  const linked=query.has('turn')||query.has('view')
  const [data,ready]=useState<Recording|null>(null),[error,fail]=useState('')
  const [view,look]=useState<View>(()=>({makers:0,gone:1,split:'split'} as Record<string,View>)[query.get('view')??'']??0)
  const [playing,play]=useState(false),[speed,pace]=useState(1),[turn,mark]=useState(0)
  const [opening,open]=useState(false),[card,present]=useState(false),[caption,say]=useState('')
  const clock=useRef(0)
  // Whether closing the card carries on playing.
  const resume=useRef(false)
  // The loop reads the latest values without restarting.
  const state=useRef({view,playing,speed,opening});state.current={view,playing,speed,opening}
  const jump=(t:number)=>{clock.current=t;mark(Math.floor(t))}

  useEffect(()=>{load('/crash/seed-1.json').then(d=>{
    const start=d.first+VISIBLE,end=d.first+d.count-1
    try{scene.current=new Landscape(canvas.current!,d,OPENING.from)}catch{return fail('This browser could not start WebGL 2.')}
    if(still)scene.current.calm()
    if(linked)scene.current.glide=false
    const asked=Number(query.get('turn')??start)
    jump(Math.min(end,Math.max(start,Number.isFinite(asked)?asked:start)))
    ready(d)
    if(!still&&!linked){jump(OPENING.from);open(true);play(true)}
  }).catch(e=>fail(String(e.message??e)))},[])

  useEffect(()=>{
    if(!data)return
    const land=scene.current!,end=data.first+data.count-1
    let ratio=Math.min(devicePixelRatio,1.5),frame=0,then=0,slow=0,seen=0,cutting=false,marks:Marks[]=[],shown:View|null=null
    const fit=()=>land.resize(innerWidth,innerHeight,ratio)
    const loop=(now:number)=>{
      frame=requestAnimationFrame(loop)
      const s=state.current,gap=then?now-then:16;then=now
      // Two slow stretches lower the resolution one step. It never climbs back, so it cannot flicker.
      if(gap<200){seen++;if(gap>20)slow++}
      if(seen===90){if(slow>30&&ratio>1){ratio=Math.max(1,ratio-.25);fit()};seen=slow=0}
      if(s.view!==shown){
        shown=s.view;land.show(s.view)
        marks=land.panes.map((arm,i)=>new Marks(holders.current[i]!,data,arm))
      }
      if(s.playing&&!cutting){
        const next=Math.min(end,clock.current+Math.min(gap,100)/1000*PACE*s.speed)
        if(Math.floor(next)!==Math.floor(clock.current))mark(Math.floor(next))
        clock.current=next
        if(s.opening&&s.view===0&&next>=data.shock[1]+OPENING.after){
          // Back to just before the shock, in the other arm.
          cutting=true;canvas.current!.classList.add('cut')
          setTimeout(()=>{
            cutting=false;canvas.current?.classList.remove('cut')
            if(!state.current.opening)return
            jump(OPENING.again);look(1);say('Same seed. Same selling. Now 14 of 15 makers leave.')
            setTimeout(()=>say(''),5200)
          },450)
        }else if(s.opening&&s.view===1&&next>=OPENING.to){
          clock.current=OPENING.to;mark(OPENING.to)
          play(false);open(false);say('');resume.current=true;present(true)
        }else if(next>=end)play(false)
      }
      land.draw(clock.current)
      marks.forEach(m=>m.update(land,clock.current))
      document.body.dataset.ready='1';document.body.dataset.ratio=String(ratio)
    }
    // Only for crash-perf.mjs, which times whole frames on the GPU.
    if(query.has('measure'))Object.assign(window,{landscape:land})
    fit()
    addEventListener('resize',fit)
    frame=requestAnimationFrame(loop)
    return ()=>{cancelAnimationFrame(frame);removeEventListener('resize',fit)}
  },[data])

  // Any input hands control to the viewer without stopping playback.
  const take=()=>{open(false);say('')}
  const toggle=()=>{take();if(!playing&&data&&clock.current>=data.first+data.count-1)jump(data.first+VISIBLE);play(!playing)}
  const replay=()=>{
    present(false);scene.current!.reset();look(0);jump(still?data!.first+VISIBLE:OPENING.from)
    open(!still);play(!still);scene.current!.glide=!still
  }
  useEffect(()=>{
    const key=(e:KeyboardEvent)=>{
      if(e.metaKey||e.ctrlKey||e.altKey||card)return
      if(e.key==='r'||e.key==='R')scene.current?.reset()
      else if(e.key===' '&&!(e.target instanceof HTMLButtonElement)){e.preventDefault();toggle()}
    }
    addEventListener('keydown',key)
    return ()=>removeEventListener('keydown',key)
  })
  const drag=(e:React.PointerEvent)=>{if(e.buttons&1){take();scene.current?.orbit(e.movementX,e.movementY)}}
  if(error)return <p role="alert">{error}</p>
  const views:[View,string][]=[[0,'Makers stay'],[1,'Makers gone'],['split','Split']]
  const start=data?data.first+VISIBLE:0,end=data?data.first+data.count-1:1
  const place=(t:number)=>100*(t-start)/(end-start)+'%'
  return <main className={view==='split'?'split':''}>
    <canvas ref={canvas} aria-label="Order book landscape" onPointerDown={e=>e.currentTarget.setPointerCapture(e.pointerId)} onPointerMove={drag}
      onWheel={e=>{take();scene.current?.orbit(0,0,Math.exp(e.deltaY*.001))}}/>
    {data&&<>
      <div className="shade"/><div className="panes">{(view==='split'?[0,1]:[view]).map((arm,i)=><div className="pane" key={i}>
        <div className="marks" style={{position:'absolute',inset:0}} ref={el=>{holders.current[i]=el}}/>
        <Readout data={data} arm={arm} turn={turn}/></div>)}</div>
      <header><h1>Was it the selling, or the missing buyers?</h1><small>Simulated market, recorded engine run, seed {data.seed}</small></header>
      {caption&&<p className="caption">{caption}</p>}
      <footer className="dock">
        <button className="play" onClick={toggle}>{playing?'Pause':'Play'}</button>
        <span className="turn">Turn {count(turn)} · {turn<data.shock[0]?'Calm':turn<=data.shock[1]?'Shock':'Recovery'}</span>
        <div className="track"><u style={{left:place(data.shock[0]),right:`calc(100% - ${place(data.shock[1])})`}}/>
          <input type="range" aria-label="Turn" min={start} max={end} value={turn} onChange={e=>{take();jump(+e.target.value)}}/></div>
        <div>{[1,2,4].map(v=><button key={v} aria-pressed={speed===v} onClick={()=>{take();pace(v)}}>{v}x</button>)}</div>
        <div>{views.map(([v,name])=><button key={name} aria-pressed={view===v} onClick={()=>{take();look(v)}}>{name}</button>)}</div>
        <button onClick={()=>scene.current?.reset()}>Reset view (R)</button>
        <button onClick={()=>{take();resume.current=playing;play(false);present(true)}}>Result</button>
        <p className="notes">Smoothed between turns. The river's glow averages nearby last prices within 3 turns. The thin line and sparks are exact. Blue sparks: buyer was the aggressor. Amber: seller.</p>
      </footer>
      {card&&<Card seed={data.seed} close={()=>{present(false);if(resume.current){resume.current=false;play(true)}}} replay={replay}/>}
    </>}
  </main>
}
createRoot(document.getElementById('root')!).render(<Crash/>)
