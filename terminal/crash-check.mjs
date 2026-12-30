// Hero screen checks. Needs a build and the local Chrome, but no gateway.
import {chromium} from 'playwright-core'
import {preview} from 'vite'
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
const raw=JSON.parse(readFileSync('public/crash/seed-1.json','utf8'))
const summary=JSON.parse(readFileSync('../research/crash-summary.json','utf8'))
const web=await preview({preview:{host:'127.0.0.1',port:4191,strictPort:false}})
const url=web.resolvedUrls.local[0]+'crash.html'
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--use-angle=metal','--enable-gpu','--ignore-gpu-blocklist']})
const errors=[]
const open=async(query='',options={})=>{
  const page=await browser.newPage({viewport:{width:1470,height:956},...options})
  page.setDefaultTimeout(15000)
  page.on('pageerror',e=>errors.push(e.message))
  page.on('console',m=>{if(m.type()==='error'||m.text().includes('THREE'))errors.push(m.text())})
  page.on('request',r=>{if(r.url().includes('/v1'))errors.push('Contacted the gateway')})
  await page.goto(url+query)
  await page.locator('body[data-ready]').waitFor()
  return page
}
const seek=(page,turn)=>page.evaluate(turn=>new Promise(done=>{
  const el=document.querySelector('input[type=range]')
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(el,turn)
  el.dispatchEvent(new Event('input',{bubbles:true}))
  requestAnimationFrame(()=>requestAnimationFrame(()=>done([...document.querySelectorAll('.price')].map(p=>[+p.dataset.x,+p.dataset.y]))))
}),turn)
const text=(page,id)=>page.getByTestId(id).allTextContents()
const press=(page,name)=>page.getByRole('button',{name,exact:true}).click()
const turnOf=async page=>Number((await page.locator('.turn').textContent()).match(/[\d,]+/)[0].replace(',',''))
try{
  // The latest price stays comfortably in frame in every view, calm through recovery.
  await Promise.all([[1470,956],[1920,1080]].flatMap(([width,height])=>['makers','gone','split'].map(async view=>{
    const page=await open(`?view=${view}&turn=1701`,{viewport:{width,height}})
    let left=1,right=0
    for(let t=1701;t<=2800;t+=t>1990&&t<2260?3:15){
      const spots=await seek(page,t)
      assert.equal(spots.length,view==='split'?2:1)
      for(const [x,y] of spots){
        left=Math.min(left,x);right=Math.max(right,x)
        assert.ok(x>.1&&x<.9&&y>.3&&y<.92,`${view} turn ${t}: ${x} ${y}`)
      }
    }
    console.log(width,view,'price stays between',left.toFixed(2),'and',right.toFixed(2),'of the width')
    await page.close()
  })))

  // Readouts match the recording, and the empty book is described truthfully.
  const page=await open('?view=split&turn=2140')
  const at=(arm,t)=>raw.arms[arm].turns[t-raw.first_turn]
  const unfilled=(arm,t)=>raw.arms[arm].turns.slice(0,t-raw.first_turn+1).reduce((s,r)=>s+r[7]-r[8],0)
  for(const t of [2016,2100,2140,2200,2800]){
    await seek(page,t)
    const [bids,lost]=[await text(page,'bids'),await text(page,'unfilled')]
    for(const arm of [0,1]){
      assert.equal(bids[arm],at(arm,t)[1].toLocaleString('en-IN'))
      assert.ok(lost[arm].startsWith(unfilled(arm,t)+'of'),lost[arm])
    }
  }
  assert.deepEqual(await page.locator('.info dt').allTextContents().then(x=>x.filter(t=>t.includes('fall'))),['Max fall so far','Max fall so far'])
  const falls=(await text(page,'fall')).map(parseFloat)
  raw.arms.forEach((a,i)=>assert.equal(falls[i],+a.result.drawdown.toFixed(2)))
  const states=async t=>{await seek(page,t);return page.locator('.state').allTextContents()}
  assert.deepEqual(await states(2118),['',''])
  assert.deepEqual(await states(2119),['','NO BIDSprice stopped: nobody left to buy'])
  assert.deepEqual(await states(2163),['','NO BIDSprice stopped: nobody left to buy'])
  // Two buyers lift the asks at 2,164. The price moved, so the screen may not say it stopped.
  assert.deepEqual(await states(2164),['','NO BIDSlast trade was a buyer paying the ask'])
  assert.deepEqual(await states(2208),['',''])
  assert.equal((await page.locator('body').textContent()).toLowerCase().includes('recovered'),false)
  await seek(page,2050)
  const labels=await page.locator('.ghost').evaluateAll(els=>els.map(e=>e.style.visibility))
  assert.deepEqual(labels,['hidden','visible'])

  // Split panes share one camera. Dragging holds it, R gives the path back.
  const marks=()=>page.locator('.price').evaluateAll(els=>els.map(e=>+e.dataset.x))
  const ticks=()=>page.locator('.marks').evaluateAll(els=>els.map(e=>[...e.children].find(c=>c.textContent==='₹23.00').style.transform))
  const [a,b]=await ticks();assert.equal(a,b)
  const before=await marks()
  await page.mouse.move(700,500);await page.mouse.down();await page.mouse.move(860,540,{steps:4});await page.mouse.up()
  await page.waitForTimeout(80)
  assert.notDeepEqual(await marks(),before)
  const [c,d]=await ticks();assert.equal(c,d)
  await page.keyboard.press('r');await page.waitForTimeout(900)
  assert.deepEqual(await marks(),before)

  await press(page,'4x');await press(page,'Play')
  await page.waitForTimeout(1000)
  await press(page,'Pause')
  const ran=await turnOf(page)-2050
  assert.ok(ran>35&&ran<100,'4x moved '+ran)

  // Closing card: numbers come from the study file.
  await press(page,'Result')
  const card=page.getByRole('dialog')
  await card.getByText('It took both.').waitFor()
  const rows=await card.locator('dd').allTextContents()
  assert.deepEqual(rows,['selling','withdrawal','both'].map(k=>summary.cases[k].drawdown.toFixed(2)+'%'))
  await card.getByText(`Average maximum price fall, ${summary.seeds} simulated runs. This screen shows run 1.`).waitFor()
  await card.getByText('In this model, makers were made to leave.').waitFor()
  await page.keyboard.press('Escape')
  await card.waitFor({state:'detached'})
  const stopped=await turnOf(page);await page.waitForTimeout(300)
  assert.equal(await turnOf(page),stopped,'Closing a card opened while paused must not start playback')
  for(const [width,height] of [[1470,956],[1280,800]]){
    await page.setViewportSize({width,height})
    const over=await page.evaluate(()=>[document.documentElement,...document.querySelectorAll('.info,.dock')].some(e=>e.scrollWidth>e.clientWidth+1||e.getBoundingClientRect().right>innerWidth))
    assert.equal(over,false,'Overflow at '+width)
  }
  await page.close()

  // The scale label never touches the old book's outline, the price line, a readout or any other label.
  await Promise.all([[1470,956],[1920,1080],[1280,800]].flatMap(([width,height])=>['makers','gone','split'].map(async view=>{
    const page=await open(`?view=${view}&turn=1701&measure`,{viewport:{width,height}})
    for(let t=1701;t<=2800;t+=t>1990&&t<2260?5:25){
      await seek(page,t)
      const hits=await page.evaluate(({t,raw})=>{
        const land=window.landscape,found=[]
        document.querySelectorAll('.pane').forEach((pane,i)=>{
          const box=pane.getBoundingClientRect(),arm=land.panes[i],data=land.data,PAD=6
          const areas=[pane.querySelector('.ruler'),pane.querySelector('.ruler i')].map(e=>e.getBoundingClientRect())
          const points=(name,xs)=>{
            const at=xs.map(p=>[box.left+p.x*box.width,box.top+p.y*box.height])
            // Step along every segment, a few pixels at a time.
            for(let k=1;k<at.length;k++)for(let f=0;f<=1;f+=.05){
              const x=at[k-1][0]*(1-f)+at[k][0]*f,y=at[k-1][1]*(1-f)+at[k][1]*f
              if(areas.some(a=>x>a.left-PAD&&x<a.right+PAD&&y>a.top-PAD&&y<a.bottom+PAD)){found.push(name);return}
            }
          }
          const row=(2000-data.first)*data.width,cells=data.arms[1].cells
          if(arm===1&&t>=2001&&t<=2200)points('outline',Array.from({length:data.width},(_,k)=>land.project(data.low+k,Math.max(cells[(row+k)*4],cells[(row+k)*4+1]))))
          const path=[]
          for(let u=Math.max(data.first,t-300);u<=t;u++){
            const p=data.arms[arm].path[u-data.first],c=((u-data.first)*data.width+p.last-data.low)*4,x=data.arms[arm].cells
            path.push(land.project(p.last,Math.max(x[c],x[c+1]),(u-t)*.5))
          }
          points('price line',path)
          for(const e of document.querySelectorAll('header h1,.info h2,.info dl,.info .state b,.marks>span:not(.ruler)')){
            if(getComputedStyle(e).visibility==='hidden')continue
            const b=e.getBoundingClientRect()
            if(areas.some(a=>a.left<b.right&&a.right>b.left&&a.top<b.bottom&&a.bottom>b.top))found.push(e.className||e.tagName)
          }
        })
        return found
      },{t})
      assert.deepEqual(hits,[],`Scale label at ${width} ${view} turn ${t}`)
    }
    await page.close()
  })))

  // The opening runs control through the shock, cuts to just before it without makers, then shows the card.
  const intro=await open()
  await intro.clock.install()
  const began=await turnOf(intro)
  assert.ok(began>=1900&&began<1960,'Opening starts at '+began)
  let seconds=(began-1900)/12.5
  const until=async(label,done)=>{for(let i=0;i<300;i++){if(await done())return;await intro.clock.runFor(250);seconds+=.25}throw Error('Opening never reached: '+label)}
  let last=0
  await until('second arm',async()=>{if((await intro.locator('.info h2').textContent())==='Selling, makers gone')return true;last=await turnOf(intro)})
  assert.ok(last>=2200&&last<=2230,'Cut at '+last)
  assert.ok(Math.abs(await turnOf(intro)-1970)<8)
  await until('card',async()=>await intro.getByRole('dialog').count()===1)
  console.log('Opening lasts about',seconds.toFixed(1),'s at 1x')
  assert.ok(seconds>=45&&seconds<=50)
  assert.equal(await turnOf(intro),2230)
  // Exploring carries on from there, to the end of the recording.
  await press(intro,'Explore the run')
  await intro.clock.runFor(2000)
  const on=await turnOf(intro)
  assert.ok(on>2240&&on<2270,'Explore continued to '+on)
  await until('end',async()=>await turnOf(intro)===2800)
  assert.equal(await intro.getByRole('dialog').count(),0)
  await press(intro,'Result');await press(intro,'Replay')
  await until('restart',async()=>(await intro.locator('.info h2').textContent())==='Selling, makers stay')
  assert.ok(await turnOf(intro)<1960)
  await intro.close()

  // Reduced motion: nothing moves until asked.
  const calm=await open('',{reducedMotion:'reduce'})
  const first=await turnOf(calm);await calm.waitForTimeout(500)
  assert.equal(first,1701);assert.equal(await turnOf(calm),1701)
  await press(calm,'Makers gone');await press(calm,'Play');await calm.waitForTimeout(500)
  assert.ok(await turnOf(calm)>1701)
  assert.deepEqual(errors,[])
  console.log('CRASH checks passed')
}finally{await browser.close();web.httpServer.close()}
