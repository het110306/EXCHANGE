// Stills for review, taken on a 2x display, halved to 1920x1080 and saved as the best WebP under 490 KB.
// node crash-look.mjs [DIRECTORY] [EXTRA SHOTS AS JSON]
import {chromium} from 'playwright-core'
import {preview} from 'vite'
import {mkdirSync,writeFileSync} from 'node:fs'
import assert from 'node:assert/strict'
const out=process.argv[2]??'../docs/crash/look'
mkdirSync(out,{recursive:true})
const web=await preview({preview:{port:4190,strictPort:false}})
const browser=await chromium.launch({channel:'chrome',headless:true,args:['--use-angle=metal','--enable-gpu','--ignore-gpu-blocklist']})
const shots=[['1-calm','makers',1990],['2-turn-2100-makers-gone','gone',2100],['3-split-turn-2100','split',2100]]
try{
  const page=await browser.newPage({viewport:{width:1920,height:1080},deviceScaleFactor:2})
  const errors=[]
  page.on('pageerror',e=>errors.push(e.message))
  page.on('console',m=>{if(m.type()==='error'||m.text().includes('THREE'))errors.push(m.text())})
  const press=await browser.newPage()
  const shoot=async name=>{
    const png=(await page.screenshot()).toString('base64')
    const {data,quality,psnr}=await press.evaluate(async png=>{
      const image=await createImageBitmap(await (await fetch('data:image/png;base64,'+png)).blob(),{resizeWidth:1920,resizeHeight:1080,resizeQuality:'high'})
      const canvas=new OffscreenCanvas(1920,1080),ink=canvas.getContext('2d')
      ink.drawImage(image,0,0)
      const want=ink.getImageData(0,0,1920,1080).data
      for(let quality=.98;;quality-=.01){
        const blob=await canvas.convertToBlob({type:'image/webp',quality})
        if(blob.size>490*1024)continue
        ink.drawImage(await createImageBitmap(blob),0,0)
        const got=ink.getImageData(0,0,1920,1080).data
        let error=0
        for(let i=0;i<got.length;i++)error+=(got[i]-want[i])**2
        const psnr=10*Math.log10(255**2/(error/(got.length*.75)))
        const bytes=new Uint8Array(await blob.arrayBuffer());let data=''
        for(let i=0;i<bytes.length;i+=8192)data+=String.fromCharCode(...bytes.subarray(i,i+8192))
        return {data:btoa(data),quality,psnr}
      }
    },png)
    const file=Buffer.from(data,'base64')
    writeFileSync(`${out}/${name}.webp`,file)
    console.log(name,(file.length/1024).toFixed(0)+' KB','quality',quality.toFixed(2),'PSNR',psnr.toFixed(1)+' dB')
  }
  const visit=async query=>{
    await page.goto(web.resolvedUrls.local[0]+'crash.html'+query)
    await page.locator('body[data-ready]').waitFor({timeout:15000})
    await page.waitForTimeout(250)
  }
  for(const [name,view,turn] of [...shots,...process.argv[3]?JSON.parse(process.argv[3]):[]]){
    await visit(`?view=${view}&turn=${turn}`)
    await shoot(name)
  }
  assert.deepEqual(errors,[])
}finally{await browser.close();web.httpServer.close()}
