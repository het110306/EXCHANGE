import {useEffect,useRef} from 'react'
import * as ec from 'echarts/core'
import {CandlestickChart,LineChart,BarChart,HeatmapChart} from 'echarts/charts'
import {GridComponent,TooltipComponent,DataZoomComponent,VisualMapComponent} from 'echarts/components'
import {CanvasRenderer} from 'echarts/renderers'
import {studies,money,type State} from './model'
import type {Book,Level} from './wire'

ec.use([CandlestickChart,LineChart,BarChart,HeatmapChart,GridComponent,TooltipComponent,DataZoomComponent,VisualMapComponent,CanvasRenderer])
const green='#33d598',red='#ff6067'
const grid={left:16,right:64,top:20,bottom:30}
const axis={axisLine:{show:false},axisTick:{show:false},axisLabel:{color:'#adb1b6',fontFamily:'monospace',fontSize:11},splitLine:{lineStyle:{color:'#202020'}}}
const y={...axis,type:'value',position:'right',scale:true}
export function Chart({s,b,mode,size,overlays}:{overlays?:string[],s:State,b:Book,mode:string,size:number}){
  const ref=useRef<HTMLDivElement>(null)
  const k=b.symbol,t=s.tape[k],tick=s.ticks[k],samples=s.samples[k]
  const empty=mode==='Price'?!t.length:mode==='Depth'?!b.bids.length&&!b.asks.length:samples.length<2
  useEffect(()=>{
    if(!ref.current||empty)return
    const chart=ec.init(ref.current,undefined,{renderer:'canvas'})
    const price=(p:bigint|string)=>Number(BigInt(p)*tick)/100
    const common={animation:false,grid,yAxis:y,tooltip:{trigger:'axis',confine:true,transitionDuration:0,backgroundColor:'#101010',borderColor:'#594629',textStyle:{color:'#edf3f9',fontSize:12},axisPointer:{type:'cross',snap:true,label:{backgroundColor:'#ffa529',color:'#090909',fontFamily:'monospace'},crossStyle:{color:'#aaa'}}}}
    if(mode==='Price'){
      const bars=studies(t,size)
      const colors=['#ffab28','#78b5ff','#d5a0ff']
      const averages=(['vwap','fast','slow'] as const).flatMap((key,i)=>{
        const name=['VWAP','SMA10','SMA20'][i]
        if(!overlays?.includes(name))return []
        return [{name,type:'line',symbol:'none',color:colors[i],lineStyle:{width:1.4},
          data:bars.map(bar=>{
            const v=bar[key]
            return v?Number(v.numerator*tick)/Number(v.denominator)/100:null
          })}]
      })
      const x={...axis,type:'category',data:bars.map(r=>'#'+r.seq),splitLine:{show:false}}
      const last=bars.at(-1)!.ohlc
      const tooltip=({dataIndex:i}:{dataIndex:number})=>{
        const bar=bars[i]
        const [o,c,l,h]=bar.ohlc.map(p=>money(p*tick))
        return ['#'+bar.seq+'　'+k,'O '+o+'　H '+h,'L '+l+'　C '+c,'Volume '+bar.volume,
          ...averages.map(line=>line.name+' '+(line.data[i]?.toFixed(3)??'—'))].join('<br/>')
      }
      chart.setOption({...common,tooltip:{...common.tooltip,textStyle:{fontFamily:'monospace',color:'#eee',fontSize:12},formatter:(items:{dataIndex:number}[])=>items.length?tooltip(items[0]):''},grid:[{...grid,bottom:'25%'},{...grid,top:'79%'}],
        axisPointer:{link:[{xAxisIndex:'all'}]},dataZoom:[{type:'inside',xAxisIndex:[0,1],startValue:Math.max(0,bars.length-84)}],
        xAxis:[{...x,axisLabel:{show:false}},{...x,gridIndex:1}],
        yAxis:[{...y,axisLabel:{...axis.axisLabel,formatter:(v:number)=>v.toFixed(2)}},{...y,gridIndex:1,scale:false,splitNumber:2}],
        series:[...averages,{name:'OHLC',type:'candlestick',data:bars.map(r=>r.ohlc.map(price)),itemStyle:{color:green,color0:red,borderColor:green,borderColor0:red}},
          {type:'line',silent:true,symbol:'none',tooltip:{show:false},data:bars.map(()=>price(last[1])),lineStyle:{width:1,type:'dashed',color:'#ddd',opacity:0.45}},
          {name:'Volume',type:'bar',xAxisIndex:1,yAxisIndex:1,data:bars.map(r=>({value:Number(r.volume),itemStyle:{color:r.ohlc[1]>=r.ohlc[0]?green:red,opacity:0.55}}))}]})
    }else if(mode==='Depth'){
      function side(rows:Level[],color:string,name:string){
        let total=0n
        return {name,type:'line',step:'end',symbol:'circle',symbolSize:6,color,areaStyle:{opacity:0.22},data:rows.map(r=>[price(r.ticks),Number(total+=BigInt(r.lots))])}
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
        visualMap:{show:false,min:-max,max,inRange:{color:['#ff7267','#823231','#080808','#145642','#40cb96']}},series:[{type:'heatmap',itemStyle:{borderWidth:.4,borderColor:'#111'},data:cells}]})
    }
    const observer=new ResizeObserver(()=>chart.resize())
    observer.observe(ref.current)
    return ()=>{observer.disconnect();chart.dispose()}
  },[b,mode,size,empty,overlays])
  return empty?<center>Insufficient {mode==='Price'?'executions':mode==='Depth'?'depth':'observed book updates'}</center>:<div className="canvas" ref={ref}/>
}
