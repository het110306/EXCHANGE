// Serves the built recording on loopback and opens it. No gateway, login or token.
import {preview} from 'vite'
const web=await preview({preview:{host:'127.0.0.1',port:4174,strictPort:false,open:'/crash.html'}})
console.log(web.resolvedUrls.local[0]+'crash.html')
