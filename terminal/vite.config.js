const local = {host:'127.0.0.1', strictPort:true, cors:false,
  proxy:{'/v1':{target:'http://127.0.0.1:8080',ws:true}}}
export default {server:local, preview:local}
