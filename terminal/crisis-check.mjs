import {chromium} from 'playwright-core'
import {start} from './launch.mjs'
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
import {defaults,empty,analyze} from './research.ts'

const row={asset:0,books:Array(3).fill([null,0,0,null]),equity:null,orders:0,rejects:0,blocked:0,fills:[]}
const dry=analyze({...empty(),rows:Array(1300).fill(row)},defaults)
assert.ok(dry.corr.flat().every(v=>v===null))
assert.equal(dry.portfolioDD,null)
for(const [key,v] of Object.entries(dry.markets[0].metrics)){
  if(['baselineBid','shockBid','twoSided','blocked','volume'].includes(key))assert.equal(v,0)
  else if(key==='recoveryStatus')assert.equal(v,'unknown')
  else assert.equal(v,null)
}
const {keys,url,close}=await start(true)
let browser
try{
  browser=await chromium.launch({channel:'chrome',headless:true})
  const page=await browser.newPage({viewport:{width:1440,height:900}})
  page.setDefaultTimeout(12000)
  const errors=[]
  page.on('pageerror',e=>{errors.push(e.message);console.error(e.message)})
  const click=name=>page.getByRole('button',{name:new RegExp('^'+name+'$','i')}).first().click()
  const state=text=>page.locator('.crisis .simbar b',{hasText:text}).waitFor()
  await page.goto(url)
  await page.locator('input').fill(keys.join(' '))
  await click('Connect to exchange')
  await page.getByText('Empty simulated session').waitFor()
  await page.keyboard.press('6')
  await state('Ready')
  await page.getByLabel('Seed',{exact:true}).fill('1')
  await click('Start')
  await page.locator('.crisis .simbar span',{hasText:'100 /'}).waitFor()
  await click('Pause')
  await state('Paused')
  await click('Trading')
  await page.getByLabel('Limit price').fill('22.00')
  await click('Buy ALPHA')
  await page.getByText('ALPHA rested',{exact:false}).waitFor()
  await click('×')
  await page.keyboard.press('/')
  await page.keyboard.type('lab')
  await page.keyboard.press('Enter')
  await state('Paused')
  await click('Resume')
  await state('Complete')
  for(const [width,height] of [[1440,900],[1280,800]]){
    await page.setViewportSize({width,height})
    await page.mouse.move(1,1)
    await page.waitForTimeout(400)
    const overflow=await page.evaluate(()=>[document.documentElement,...document.querySelectorAll('section,header,footer,.crisis,.simbar,.paths')].filter(el=>
      el.scrollWidth>el.clientWidth+1||el.scrollHeight>el.clientHeight+1
    ).map(el=>[el.className,el.clientWidth,el.scrollWidth,el.clientHeight,el.scrollHeight]))
    console.log(width,overflow)
    await page.screenshot({path:'shots/lab'+(width===1280?'-1280':'')+'.png'})
    assert.deepEqual(overflow,[])
  }
  const download=async name=>{
    const pending=page.waitForEvent('download')
    await click(name+' ↓')
    return readFileSync(await (await pending).path(),'utf8')
  }
  const data=JSON.parse(await download('JSON'))
  assert.equal(data.results[1].markets[0].blocked,33)
  assert.equal(data.results[1].markets[0].recovery,248)
  assert.ok((await download('CSV')).includes('/results/1/markets/0/blocked,"33"'))
  await page.getByLabel('Research instrument').selectOption('2')
  await page.getByText(/GAMMA · Statistics/).waitFor()
  await click('Reset')
  await state('Ready')
  await page.getByLabel('Scenario').selectOption('Withdrawal')
  await click('Start')
  await page.locator('.crisis .simbar span',{hasText:'100 /'}).waitFor()
  await click('Stop')
  await state('Stopped')
  await click('Reset')
  await state('Ready')
  assert.deepEqual(errors,[])
  console.log('LAB checks passed')
}finally{await browser?.close();close()}
