import {useEffect,useRef} from 'react'
import * as ec from 'echarts/core'
import {CandlestickChart,LineChart,BarChart,HeatmapChart} from 'echarts/charts'
import {GridComponent,TooltipComponent,DataZoomComponent,VisualMapComponent} from 'echarts/components'
import {CanvasRenderer} from 'echarts/renderers'
import {candles,type State} from './model'
import type {Book,Level} from './wire'

ec.use([CandlestickChart,LineChart,BarChart,HeatmapChart,GridComponent,TooltipComponent,DataZoomComponent,VisualMapComponent,CanvasRenderer])
const green='#35d5a1',red='#fa6878'
const grid={left:16,right:64,top:20,bottom:30}
const axis={axisLine:{show:false},axisTick:{show:false},axisLabel:{color:'#88939f',fontFamily:'monospace',fontSize:10},splitLine:{lineStyle:{color:'#20262d'}}}
const y={...axis,type:'value',position:'right',scale:true}
export function Chart({s,b,mode,size}:{s:State,b:Book,mode:string,size:number}){
  const ref=useRef<HTMLDivElement>(null)
  const k=b.symbol,t=s.tape[k],tick=s.ticks[k],samples=s.samples[k]
  const empty=mode==='Price'?!t.length:mode==='Depth'?!b.bids.length&&!b.asks.length:samples.length<2
  useEffect(()=>{
    if(!ref.current||empty)return
    const chart=ec.init(ref.current,undefined,{renderer:'canvas'})
    const price=(p:bigint|string)=>Number(BigInt(p)*tick)/100
    const common={animation:false,grid,yAxis:y,tooltip:{trigger:'axis',confine:true,backgroundColor:'#151b23',borderColor:'#35404b',textStyle:{color:'#edf3f9',fontSize:12},axisPointer:{type:'cross'}}}
    if(mode==='Price'){
      const bars=candles(t,size)
      const x={...axis,type:'category',data:bars.map(r=>'#'+r.seq),splitLine:{show:false}}
      const last=bars.at(-1)!.ohlc
      chart.setOption({...common,grid:[{...grid,bottom:'25%'},{...grid,top:'79%'}],
        axisPointer:{link:[{xAxisIndex:'all'}]},dataZoom:[{type:'inside',xAxisIndex:[0,1],startValue:Math.max(0,bars.length-84)}],
        xAxis:[{...x,axisLabel:{show:false}},{...x,gridIndex:1}],
        yAxis:[{...y,axisLabel:{...axis.axisLabel,formatter:(v:number)=>v.toFixed(2)}},{...y,gridIndex:1,scale:false,splitNumber:2}],
        series:[{name:'OHLC',type:'candlestick',data:bars.map(r=>r.ohlc.map(price)),itemStyle:{color:green,color0:red,borderColor:green,borderColor0:red}},
          {type:'line',silent:true,symbol:'none',tooltip:{show:false},data:bars.map(()=>price(last[1])),lineStyle:{width:1,type:'dashed',color:green,opacity:0.45}},
          {name:'Volume',type:'bar',xAxisIndex:1,yAxisIndex:1,data:bars.map(r=>({value:Number(r.volume),itemStyle:{color:r.ohlc[1]>=r.ohlc[0]?green:red,opacity:0.55}}))}]})
    }else if(mode==='Depth'){
      function side(rows:Level[],color:string,name:string){
        let total=0n
        return {name,type:'line',step:'end',color,areaStyle:{opacity:0.14},data:rows.map(r=>[price(r.ticks),Number(total+=BigInt(r.lots))])}
      }
      chart.setOption({...common,grid:{...grid,left:38},xAxis:{...axis,type:'value',scale:true},yAxis:{...y,scale:false},
        series:[side(b.bids,green,'Bid lots'),side(b.asks,red,'Ask lots')]})
    }else{
      const cells:number[][]=[]
      const levels=Array.from(new Set(samples.flatMap(({book})=>[...book.bids,...book.asks].map(l=>price(l.ticks))))).sort((a,b)=>a-b)
      samples.forEach(({book},i)=>{
        for(const r of book.bids)cells.push([i,levels.indexOf(price(r.ticks)),Number(r.lots)])
        for(const r of book.asks)cells.push([i,levels.indexOf(price(r.ticks)),-Number(r.lots)])
      })
      const max=cells.reduce((n,c)=>Math.max(n,Math.abs(c[2])),1)
      chart.setOption({...common,tooltip:{confine:true,formatter:({data:[i,j,v]}:{data:number[]})=>
        '#'+samples[i].seq+' · '+(v>0?'Bid':'Ask')+' ₹'+levels[j].toFixed(2)+' × '+Math.abs(v)},
        xAxis:{...axis,type:'category',data:samples.map(r=>'#'+r.seq)},yAxis:{...y,type:'category',data:levels},
        visualMap:{show:false,min:-max,max,inRange:{color:[red,'#10151b',green]}},series:[{type:'heatmap',data:cells}]})
    }
    const observer=new ResizeObserver(()=>chart.resize())
    observer.observe(ref.current)
    return ()=>{observer.disconnect();chart.dispose()}
  },[b,mode,size,empty])
  return empty?<center>Insufficient {mode==='Price'?'executions':mode==='Depth'?'depth':'observed book updates'}</center>:<div className="canvas" ref={ref}/>
}
