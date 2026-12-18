import {useEffect,useRef,useState} from 'react'
export const pages=['Trading','Portfolio','Microstructure','System','Agents','Lab']
export function Command({run}:{run:(key:string)=>boolean}){
  const input=useRef<HTMLInputElement>(null)
  const [open,show]=useState(false)
  useEffect(()=>{
    function key(e:KeyboardEvent){
      if(e.key==='Escape'){input.current?.blur();return}
      if(e.altKey||e.ctrlKey||e.metaKey||e.target instanceof HTMLInputElement||e.target instanceof HTMLSelectElement)return
      if(e.key==='/'){e.preventDefault();input.current?.focus()}
      else if(/^[1-6]$/.test(e.key))run(pages[Number(e.key)-1])
    }
    window.addEventListener('keydown',key)
    return ()=>window.removeEventListener('keydown',key)
  })
  return <form className="cmd" onSubmit={e=>{
    e.preventDefault()
    if(run(input.current!.value.trim())){input.current!.value='';input.current!.blur()}
    else input.current!.select()
  }}>
    <b>›_</b><input ref={input} aria-label="Command" placeholder="Symbol or command" autoComplete="off" onFocus={()=>show(true)} onBlur={()=>show(false)}/><kbd>/</kbd>
    {open&&<div className="help">{[...pages,'ALPHA','BETA','GAMMA','Price','Depth','Liquidity'].map((v,i)=>
      <button type="button" key={v} onMouseDown={e=>{e.preventDefault();run(v);input.current?.blur()}}>{v}<small>{i<6?i+1:i<9?'SYMBOL':'CHART'}</small></button>)}</div>}
  </form>
}

export function Split({move}:{move:(value:number)=>void}){
  return <div className="split" title="Drag to resize · double click to reset" onDoubleClick={()=>move(56)}
    onPointerDown={e=>e.currentTarget.setPointerCapture(e.pointerId)}
    onPointerMove={e=>{
      if(!e.currentTarget.hasPointerCapture(e.pointerId))return
      const r=e.currentTarget.parentElement!.getBoundingClientRect()
      move(Math.min(60,Math.max(47,100*(e.clientX-r.left)/r.width)))
    }}/>
}
