const local = {host:'127.0.0.1', strictPort:true, cors:false,
  proxy:{'/v1':{target:'http://127.0.0.1:8080',ws:true}}}
// The closing card reads the study summary, which lives outside this folder.
export default {server:{...local,fs:{allow:['.','../research/crash-summary.json']}}, preview:local,
  build:{rollupOptions:{input:['index.html','crash.html']}}}
