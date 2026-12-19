import {chromium} from 'playwright-core'
import {start} from './launch.mjs'
import assert from 'node:assert/strict'
const {keys,url,close}=await start(true)
let browser
try{
 browser=await chromium.launch({channel:'chrome',headless:true})
 const page=await browser.newPage({viewport:{width:1440,height:900}})
 page.setDefaultTimeout(12000)
 const errors=[]
 page.on('pageerror',e=>{errors.push(e);console.log(e.message)})
 const click=name=>page.getByRole('button',{name:new RegExp("^"+name+"$","i")}).first().click()
 const wait=text=>page.getByText(text,{exact:false}).first().waitFor()
 const shot=async name=>{
   for(const [width,height] of [[1280,800],[1440,900]]){
     await page.setViewportSize({width,height})
     await page.mouse.move(1,1)
     await page.waitForTimeout(350)
     const overflow=await page.evaluate(()=>[document.documentElement,...document.querySelectorAll('section,nav,header,footer,.metrics,.scroll')].filter(el=>
       el.scrollWidth>el.clientWidth+1||(!el.classList.contains('scroll')&&el.scrollHeight>el.clientHeight+1)
     ).map(el=>[el.className,el.clientWidth,el.scrollWidth,el.clientHeight,el.scrollHeight]))
     assert.deepEqual(overflow,[],name+' '+width+' overflow')
     for(const scroll of await page.locator('.scroll').all()){
       const canScroll=await scroll.evaluate(node=>{
         if(node.scrollHeight<=node.clientHeight)return true
         node.scrollTop=node.scrollHeight
         const ok=node.scrollTop>0&&node.querySelector('tr:last-child').getBoundingClientRect().bottom<=node.getBoundingClientRect().bottom+1
         node.scrollTop=0
         return ok
       })
       assert.ok(canScroll,name+' '+width+' table scroll')
     }
     console.log(name,width,'fit and scroll passed')
     await page.screenshot({path:'shots/'+name+(width===1280?'-1280':'')+'.png'})
   }
 }
 const api=async path=>(await fetch(url+'v1/'+path,{headers:{Authorization:'Bearer '+keys[0]}})).json()
 await page.addInitScript(()=>{const Base=WebSocket;window.WebSocket=class extends Base{constructor(...args){super(...args);window.ws=this;window.connections=(window.connections||0)+1}}})
 await page.goto(url)
 await page.locator('input').fill('bad bad')
 await click('Connect to exchange');await wait('Check credentials')
 await page.locator('input').fill(keys.join(' '))
 await page.route('**/v1/instruments',async route=>{await new Promise(resolve=>setTimeout(resolve,350));await route.continue()})
 await click('Connect to exchange');await wait('Loading history');await wait('Empty simulated session')
 await wait('Insufficient executions')
 await click('Load seeded demo →')
 await page.getByText('Demo complete',{exact:false}).waitFor({timeout:60000}).catch(async e=>{console.log(await page.locator('aside').allTextContents());throw e})
 await wait('Seq #1488')
 await click('×');await page.waitForFunction(()=>!document.querySelector('footer').innerText.includes('—'))
 await page.locator('.levels:not(.ask) button').first().click()
 await shot('trading')
 const s=await api('snapshot')
 const b=s.books[0]
 console.log('sequence',s.sequence,'cash',s.account.available_paise,'stats',b.stats)
 const amt=n=>(Number(n)/100).toLocaleString('en-IN',{minimumFractionDigits:2})
 assert.equal(await page.locator('.metrics span').nth(4).textContent(),b.stats.volume_lots)
 const trades=(await api('trades/ALPHA?limit=500')).trades
 const vw=trades.reduce((v,t)=>v+Number(t.ticks)*5*Number(t.lots),0)/Number(b.stats.volume_lots)
 assert.equal(await page.locator('.metrics span').nth(3).textContent(),amt(Math.round(vw)))
 await click('Depth');await shot('depth')
 await click('Liquidity');await shot('liquidity')
 await click('Price')
 await page.locator('.studies button').last().click()
 await page.locator('.canvas canvas').first().hover()
 await page.waitForTimeout(200)
 await page.screenshot({path:'shots/crosshair.png'})
 await page.locator('.studies button').last().click()
 const split=await page.locator('.split').boundingBox()
 const width=()=>page.locator('.graph').evaluate(e=>e.clientWidth)
 const initial=await width()
 await page.mouse.move(split.x+3,split.y+10)
 await page.mouse.down(); await page.mouse.move(split.x-55,split.y+10);await page.mouse.up()
 assert.ok(await width()<initial)
 await page.locator('.split').dblclick()
 await page.keyboard.press('/')
 await page.getByLabel('Command').fill('BETA');await page.keyboard.press('Enter')
 await wait('Buy BETA')
 await page.locator('.strip button').first().click()
 await page.keyboard.press('3')
 await wait('Level analysis')
 await shot('microstructure')
 await click('System');await shot('system')
 await click('Portfolio');await shot('portfolio')
 assert.equal(await page.locator('.metrics span').first().textContent(),amt(s.portfolio.equity_paise))
 await page.locator('.switch').click();await wait('Account 02');await wait('WS Synced')
 await page.locator('.switch').click();await wait('Account 01');await wait('WS Synced')
 const qty=page.getByLabel('Quantity'),price=page.getByLabel('Limit price')
 await qty.fill('900');await price.fill('10');await click('Buy ALPHA');await wait('InsufficientFunds')
 await page.waitForTimeout(620);await click('Sell');await price.fill('30');await click('Sell ALPHA');await wait('InsufficientInventory')
 await page.waitForTimeout(620);await click('Buy');await qty.fill('1');await price.fill('1')
 await page.locator('.ticket .primary').dblclick();await wait('ALPHA rested')
 assert.equal((await api('snapshot')).sequence,'1491')
 await page.locator('tr').filter({hasText:'#1491'}).getByText('Cancel').click()
 await wait('ALPHA cancelled')
 await click('Market');await page.getByLabel('Budget').fill('35');await click('Buy ALPHA')
 await wait('ALPHA filled')
 assert.equal((await api('snapshot')).sequence,'1493')
 await page.evaluate(()=>window.ws.close())
 await wait('Stale');await wait('WS Synced')
 await wait('Seq #1493')
 await page.evaluate(()=>window.ws.dispatchEvent(new MessageEvent('message',{data:JSON.stringify({type:'update',sequence:'1495'})})))
 await wait('Stale');await wait('WS Synced');await wait('Seq #1493')
 // Drop an acknowledgement after commit, change instruments and retry through backpressure.
 let attempts=0
 await page.route('**/v1/orders',async route=>{
   attempts++
   if(attempts===1){await route.fetch();await route.abort()}
   else if(attempts===2)await route.fulfill({status:429,json:{error:{code:'QueueFull'}}})
   else await route.continue()
 })
 await click('Limit');await qty.fill('1');await price.fill('1')
 await click('Buy ALPHA');await wait('unconfirmed')
 await page.locator('.strip button').nth(1).click()
 await click('Retry same ID')
 await page.waitForFunction(()=>document.querySelector('[role=status]')?.innerText.includes('unconfirmed'))
 await click('Retry same ID');await wait('ALPHA rested')
 assert.equal((await api('snapshot')).sequence,'1494')
 assert.equal(attempts,3)
 assert.deepEqual(errors,[])
 console.log('Browser checks passed')
}finally{await browser?.close();close()}
