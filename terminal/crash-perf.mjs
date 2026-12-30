// Frame times at MacBook Air full screen, 1470x956 points at 2x. Opens a visible Chrome window for about 50 s. Each view runs twice, because
// the first run can catch the GPU at a low clock. With --headless nothing opens, and only the work times mean anything.
import {chromium} from 'playwright-core'
import {preview} from 'vite'
const hidden=process.argv.includes('--headless')
const web=await preview({preview:{host:'127.0.0.1',port:4192,strictPort:false}})
const browser=await chromium.launch({channel:'chrome',headless:hidden,args:hidden?['--use-angle=metal','--enable-gpu','--ignore-gpu-blocklist']:['--kiosk']})
const stat=xs=>{xs.sort((a,b)=>a-b);return {median:xs[xs.length>>1].toFixed(2),p95:xs[Math.floor(xs.length*.95)].toFixed(2)}}
try{
  const context=await browser.newContext(hidden?{viewport:{width:1470,height:956},deviceScaleFactor:2}:{viewport:null})
  const page=await context.newPage()
  if(!hidden){
    const cdp=await context.newCDPSession(page)
    const {windowId}=await cdp.send('Browser.getWindowForTarget')
    await cdp.send('Browser.setWindowBounds',{windowId,bounds:{windowState:'fullscreen'}})
    await page.waitForFunction(()=>innerWidth===screen.width,null,{timeout:5000}).catch(()=>console.log('Not full screen'))
  }
  await page.waitForTimeout(1500)
  for(const view of ['gone','split','gone','split']){
    await page.goto(web.resolvedUrls.local[0]+`crash.html?view=${view}&turn=1960&measure`)
    await page.locator('body[data-ready]').waitFor()
    await page.getByRole('button',{name:'Play',exact:true}).click()
    await page.waitForTimeout(1500)
    const shown=await page.evaluate(()=>new Promise(done=>{
      const out=[];let last=0
      const tick=t=>{if(last)out.push(t-last);last=t;out.length<480?requestAnimationFrame(tick):done(out)}
      requestAnimationFrame(tick)
    }))
    await page.getByRole('button',{name:'Pause',exact:true}).click()
    // Cost of one whole frame, waiting for the GPU to finish it.
    const cost=await page.evaluate(()=>{
      const v=window.landscape,gl=v.renderer.getContext(),px=new Uint8Array(4),out=[]
      for(let i=0;i<270;i++){
        const t=performance.now()
        v.draw(1960+i);gl.readPixels(0,0,1,1,gl.RGBA,gl.UNSIGNED_BYTE,px)
        if(i>=30)out.push(performance.now()-t)
      }
      return out
    })
    const info=await page.evaluate(()=>({window:innerWidth+'x'+innerHeight,dpr:devicePixelRatio,ratio:document.body.dataset.ratio}))
    console.log(view,info,'displayed ms',stat(shown),'late frames',shown.filter(x=>x>20).length+'/'+shown.length,'work ms',stat(cost))
  }
}finally{await browser.close();web.httpServer.close()}
