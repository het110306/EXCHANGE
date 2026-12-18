import {spawn} from 'node:child_process'
import {randomBytes} from 'node:crypto'
import {preview} from 'vite'
export async function start(test=false){
  const keys=[0,1].map(()=>randomBytes(24).toString('hex'))
  const rust=spawn('../gateway/target/release/gateway',['--memory','--port',test?'0':'8080'],{env:{...process.env,EXCHANGE_TOKEN_1:keys[0],EXCHANGE_TOKEN_2:keys[1]},stdio:['ignore','pipe','inherit']})
  process.on('exit',()=>rust.kill())
  const address=await new Promise((ok,no)=>{
    rust.once('error',no)
    rust.once('exit',()=>no(Error('Gateway failed')))
    rust.stdout.once('data',line=>ok(String(line).trim().split(' ').at(-1)))
  })
  const web=await preview(test?{preview:{host:'127.0.0.1',port:4180,strictPort:false,
    proxy:{'/v1':{target:'http://'+address,ws:true}}}}:{})
  rust.once('exit',()=>web.httpServer.close())
  return {keys,url:web.resolvedUrls.local[0],close(){rust.kill();web.httpServer.close()}}
}
if(process.argv[1]?.endsWith('/launch.mjs')){
  const {keys,url,close}=await start()
  console.log(url,'\nPrivate simulation login · paste this entire line into the terminal UI\n'+keys.join(' '))
  process.once('SIGINT',()=>{close();process.exit()})
  process.once('SIGTERM',()=>{close();process.exit()})
}
