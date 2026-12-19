// Stall the first history load while a real authenticated socket receives updates.
import {chromium} from 'playwright-core'
import assert from 'node:assert/strict'
import {start} from './launch.mjs'

const {keys,url,close}=await start(true)
let browser
try{
  browser=await chromium.launch({channel:'chrome',headless:true})
  const page=await browser.newPage()
  page.setDefaultTimeout(15000)
  const errors=[]
  page.on('pageerror',e=>errors.push(e.message))
  await page.addInitScript(()=>{
    const Base=WebSocket
    window.framesSeen=[]
    window.WebSocket=class extends Base{
      constructor(...args){
        super(...args)
        const i=window.framesSeen.push(0)-1
        this.addEventListener('message',()=>window.framesSeen[i]++)
      }
    }
  })
  let release
  const held=new Promise(resolve=>{release=resolve})
  await page.route('**/v1/instruments',async route=>{await held;await route.continue().catch(()=>{})},{times:1})
  await page.goto(url)
  await page.locator('input').fill(keys.join(' '))
  await page.getByRole('button',{name:/connect to exchange/i}).click()
  await page.locator('center',{hasText:'Loading history'}).waitFor()
  const headers={Authorization:'Bearer '+keys[0],'Content-Type':'application/json'}
  for(let i=1;i<=512;i++){
    const body=JSON.stringify({kind:'limit',request_id:'buffer-'+i,symbol:'ALPHA',side:'buy',ticks:'2000',lots:'11'})
    const res=await fetch(url+'v1/orders',{method:'POST',headers,body})
    assert.equal(res.status,422)
    assert.equal((await res.json()).sequence,String(i))
    if(i===511){
      await page.waitForFunction(()=>window.framesSeen[0]===512)
      assert.equal(await page.evaluate(()=>window.framesSeen.length),1)
    }
  }
  await page.waitForFunction(()=>window.framesSeen.length===2)
  release()
  await page.getByText('WS Synced',{exact:false}).waitFor()
  await page.getByText('Seq #512',{exact:false}).waitFor()
  assert.deepEqual(await page.evaluate(()=>window.framesSeen),[513,1])
  assert.deepEqual(errors,[])
  console.log('512 retained frames, reconnect on 513, synchronized at sequence 512')
}finally{await browser?.close();close()}
