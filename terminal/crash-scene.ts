// The recorded book as terrain. Height is linear in resting lots, on scales shared by both arms.
import * as THREE from 'three'
import {EffectComposer} from 'three/examples/jsm/postprocessing/EffectComposer.js'
import {Pass} from 'three/examples/jsm/postprocessing/Pass.js'
import {UnrealBloomPass} from 'three/examples/jsm/postprocessing/UnrealBloomPass.js'
import {OutputPass} from 'three/examples/jsm/postprocessing/OutputPass.js'
import type {Recording} from './crash-data'

export const VISIBLE=300
const COLUMNS=4
const scale={tick:1.5,turn:.5,lot:.088}

const shared=/* glsl */`
precision highp float;
precision highp sampler2D;
uniform sampler2D cells,path;
uniform vec3 scale;
uniform float now,width,count,middle,reach,still;
const vec3 ICE=vec3(.34,.72,1.),AMBER=vec3(1.22,.72,.20),HAZE=vec3(.0030,.0052,.0105);

vec4 cell(float p,float t){return texelFetch(cells,ivec2(clamp(p,0.,width-1.),clamp(t,0.,count-1.)),0);}
// Exact at every tick. Next to an empty price the surface reaches zero within half a tick.
vec2 across(float p,float t){
  float f=fract(p);
  vec2 a=cell(floor(p),t).xy,b=cell(floor(p)+1.,t).xy;
  vec2 both=mix(a,b,smoothstep(0.,1.,f));
  vec2 edge=a*(1.-smoothstep(0.,.5,f))+b*smoothstep(.5,1.,f);
  return mix(edge,both,step(.5,min(a,b)));
}
vec2 lots(float p,float t){return mix(across(p,floor(t)),across(p,floor(t)+1.),fract(t));}
// Last price, whether bids exist, whether asks exist.
vec4 trade(float t){
  vec4 a=texelFetch(path,ivec2(clamp(floor(t),0.,count-1.),0),0),b=texelFetch(path,ivec2(clamp(floor(t)+1.,0.,count-1.),0),0);
  return mix(a,b,smoothstep(0.,1.,fract(t)));
}
// Where the soft light sits: the average last price within three turns, never looking past now,
// and only over prices within five ticks, so a lone trade across the gap cannot drag it away.
// The thin line and the sparks stay on exact prices.
float stream(float t){
  float here=trade(floor(t+.5)).x,sum=0.,weight=0.;
  for(int k=-3;k<=3;k++){
    float at=floor(t+.5)+float(k),p=trade(at).x;
    float w=(4.-abs(float(k)))*step(at,now+.5)*step(0.,at)*step(abs(p-here),5.);
    sum+=w*p;weight+=w;
  }
  return weight>0.?sum/weight:here;
}
vec3 place(float p,float t,float h){return vec3((p-middle)*scale.x,h*scale.z,(t-now)*scale.y);}
float haze(float d){return exp(-pow(max(0.,d-reach)*.0072,1.5));}
`

const ground={
  vertex:shared+/* glsl */`
  in float column,row;
  out vec2 at;out vec3 world;out float skirt,flow,steady;
  uniform float front,mirror;
  void main(){
    float t=front>.5?now:max(0.,row<.5?now:ceil(now)-row);
    vec2 v=lots(column,t);
    float h=max(v.x,v.y);
    skirt=front>.5?row:1.;// Settled turns come precomputed from the second row. Only the newest few depend on now.
    if(now-t>5.){
      vec2 known=texelFetch(path,ivec2(clamp(floor(t+.5),0.,count-1.),1),0).xy;
      flow=known.x;steady=known.y;
    }else{
      flow=stream(t);
      steady=1.-smoothstep(5.,9.,max(abs(stream(t+1.)-flow),abs(flow-stream(t-1.))));
    }
    // row 1 is the top of the cut face, 0 its foot, -1 its reflection.
    if(front>.5)h*=row;
    if(mirror>.5)h=-h;
    at=vec2(column,t);world=place(column,t,h);
    gl_Position=projectionMatrix*viewMatrix*vec4(world,1.);
  }`,
  fragment:shared+/* glsl */`
  in vec2 at;in vec3 world;in float skirt,flow,steady;
  out vec4 color;
  uniform float front,mirror,offset;
  float line(float v,float w){float d=fwidth(v);return (1.-smoothstep(0.,w*d,abs(fract(v-.5)-.5)))*(1.-smoothstep(.22,.6,d));}
  void main(){
    vec2 v=lots(at.x,at.y);
    float h=max(v.x,v.y);
    vec3 tint=v.x>v.y?ICE:AMBER;
    float land=smoothstep(0.,6.,h);
    float far=haze(distance(cameraPosition,world));
    float older=smoothstep(0.,60.,at.y)*smoothstep(${VISIBLE.toFixed(1)},${(VISIBLE*.62).toFixed(1)},now-at.y);
    // The same surface below the floor, seen through it as a reflection.
    if(mirror>.5){
      // Bare floor has nothing to reflect and must not cover the floor itself.
      if(h<.3)discard;
      float sheen=.07+.60*line(at.y/2.,.8)+.25*line(at.x,.9);
      color=vec4(HAZE+tint*land*sheen*.42*exp(-h*.007)*far*older,1.);
      return;
    }
    // Slopes from the same surface, so relief is lit per pixel.
    float e=.12;
    vec2 l=lots(at.x-e,at.y),r=lots(at.x+e,at.y),b=lots(at.x,max(0.,at.y-1.)),f=lots(at.x,min(now,at.y+1.));
    vec3 n=normalize(vec3((max(l.x,l.y)-max(r.x,r.y))*scale.z/(2.*e*scale.x),1.,(max(b.x,b.y)-max(f.x,f.y))*scale.z/(2.*scale.y)));
    if(front>.5)n=vec3(0.,0.,1.);
    vec3 eye=normalize(cameraPosition-world);
    vec4 last=trade(at.y);
    vec3 river=place(flow,at.y,3.);
    float alive=min(last.y,last.z);

    vec3 key=normalize(vec3(-sign(world.x+.001)*.75,.55,.35));
    float diffuse=max(dot(n,key),0.);
    float rim=pow(1.-max(dot(n,eye),0.),3.);
    float gloss=pow(max(dot(reflect(-key,n),eye),0.),38.);
    float rise=clamp(h/170.,0.,1.);
    vec3 c=vec3(.0035,.0045,.007);
    c+=tint*land*(.008+.045*diffuse*diffuse*(.25+rise)+.035*rim*rise+.08*gloss);

    // The book as it stood on every second turn, as fine cross-sections. A faint line marks each 100 lots.
    float bold=line(h/100.,.9);
    float profile=line(at.y/2.,.8),tenth=line(at.y/20.,.9);
    // Where the lines are too dense to separate, their average brightness takes over.
    float dense=smoothstep(.22,.6,fwidth(at.y/2.));
    // Cliffs are changes between two turns. Fine verticals at each price fall away from the edge.
    float cliff=smoothstep(.80,.97,abs(n.z));
    c+=tint*land*cliff*line(at.x,.9)*(.05+.50*rise*rise+.16*rise);
    c+=tint*land*(1.-cliff)*(bold*.12*rise+(profile*.34+tenth*.14+dense*.08)*(.16+rise*1.10)*(.62+.6*diffuse));
    // Bare floor: one dot per empty price every fourth turn, and a line every 10 ticks. A scale, not depth.
    vec2 grid=abs(fract(vec2(at.x,at.y/4.)-.5)-.5)*vec2(scale.x,4.*scale.y);
    float grain=max(fwidth(world.x),fwidth(world.z)*.6);
    float dots=smoothstep(.09+grain,.02,length(grid))*(1.-smoothstep(.25,.9,grain));
    vec3 spill=mix(ICE,AMBER,smoothstep(-30.,30.,world.x));
    c+=(1.-land)*(spill*.0065+mix(spill,vec3(.7),.5)*(dots*.13+line((at.x+offset)/10.,.8)*.045));

    // The river lights the canyon walls and glazes its floor.
    vec2 away=vec2(world.x-river.x,(world.y-river.y)*.8);
    float d=length(away);
    vec3 glow=vec3(1.,.60,.24)*(.20+.80*alive);
    c+=glow*mix(vec3(1.),tint,.85*land)*steady*.13*exp(-d*.27)*(.20+max(dot(n,normalize(vec3(-away.x,3.,0.))),0.));
    c+=glow*(1.-land)*steady*(.50*exp(-away.x*away.x*.42)+.17*exp(-abs(away.x)*.30)+.014*exp(-abs(away.x)*.09));

    if(front>.5){
      float top=abs(skirt);
      float edge=1.-smoothstep(0.,2.4*fwidth(top*h),(1.-top)*h);
      // The cut face, then its fading reflection.
      c=skirt<0.?HAZE+tint*land*(.10*pow(top,2.)+.10*line(at.x,.9)*top+.22*edge)*pow(1.-.72*top,2.)
        :HAZE*.6+tint*land*(.075*pow(top,3.)+.9*edge+line(at.x,.9)*(.02+.20*top*top));
    }
    // The floor is dark glass. Everything with depth on it is opaque.
    float solid=front>.5?1.:mix(.45,1.,smoothstep(0.,1.,h));
    color=vec4(mix(HAZE,c,far*older),solid);
  }`
}
const dust={
  vertex:shared+/* glsl */`
  in float column,row;
  out vec3 tint;out float power;
  uniform float pixels;
  void main(){
    float t=floor(now)-row;
    vec4 v=cell(column,t);
    // A price holds bids or asks, never both.
    bool bid=v.x>0.;
    float h=bid?v.x:v.y,change=bid?v.z:v.w;
    if(h<.5||t<0.){gl_Position=vec4(2.,2.,2.,1.);gl_PointSize=0.;return;}
    vec3 world=place(column,t,h);
    world.y+=.06;
    gl_Position=projectionMatrix*viewMatrix*vec4(world,1.);
    float d=distance(cameraPosition,world);
    float moved=smoothstep(0.,30.,change);
    tint=bid?ICE:AMBER;
    tint=mix(tint,vec3(1.),.35*moved);
    power=(.10+.55*clamp(h/170.,0.,1.)+1.3*moved)*haze(d)*smoothstep(${VISIBLE.toFixed(1)},${(VISIBLE*.62).toFixed(1)},row);
    gl_PointSize=pixels*(1.+.7*moved)*clamp(110./d,.55,2.4);
  }`,
  fragment:/* glsl */`precision highp float;in vec3 tint;in float power;out vec4 color;
  void main(){float d=length(gl_PointCoord-.5);color=vec4(tint*power*smoothstep(.5,.1,d),1.);}`
}
const river={
  vertex:shared+/* glsl */`
  in float step_,side;
  out float across_,power;
  uniform vec2 screen;uniform float pixels,through;
  vec4 at(float t,out vec4 v){
    v=trade(t);
    vec2 h=lots(v.x,t);
    vec3 world=place(v.x,t,max(h.x,h.y));world.y+=.25;
    return projectionMatrix*viewMatrix*vec4(world,1.);
  }
  void main(){
    float t=max(0.,now-step_);
    vec4 v,w;
    vec4 a=at(t,v),b=at(max(0.,t-.2),w);
    vec2 dir=(a.xy/a.w-b.xy/b.w)*screen;
    vec2 normal=normalize(vec2(-dir.y,dir.x)+1e-5);
    float d=a.w;
    // A stale price, with no bids or no asks behind it, is dimmed.
    float alive=min(v.y,v.z);
    float size=pixels*clamp(420./d,3.,11.)*mix(.55,1.,alive);
    a.xy+=normal*side*size/screen*a.w;
    gl_Position=a;across_=side;
    // Nothing traded between two prints, so a jump is drawn faintly.
    float jump=abs(trade(floor(t)+1.).x-trade(floor(t)).x);
    power=mix(.26,1.,alive)*mix(1.,.015,smoothstep(1.2,3.,jump))*haze(d)*smoothstep(${VISIBLE.toFixed(1)},${(VISIBLE*.62).toFixed(1)},step_)*through;
  }`,
  fragment:/* glsl */`precision highp float;in float across_,power;out vec4 color;
  void main(){float x=min(abs(across_),1.);
    color=vec4((vec3(1.,.90,.72)*2.6*smoothstep(.20,.06,x)+vec3(1.,.58,.20)*.50*pow(1.-x,2.5))*power,1.);}`
}
// The last book before the makers left, drawn at the current front edge.
const ghost={
  vertex:shared+/* glsl */`
  in float column,side;
  out float across_,power;out vec3 tint;
  uniform vec2 screen;uniform float pixels,before,strength;
  void main(){
    vec2 v=lots(column,before),w=lots(column+.12,before);
    vec4 a=projectionMatrix*viewMatrix*vec4(place(column,now,max(v.x,v.y))+vec3(0.,0.,.05),1.);
    vec4 b=projectionMatrix*viewMatrix*vec4(place(column+.12,now,max(w.x,w.y))+vec3(0.,0.,.05),1.);
    vec2 dir=(b.xy/b.w-a.xy/a.w)*screen;
    a.xy+=normalize(vec2(-dir.y,dir.x)+1e-5)*side*pixels*1.1/screen*a.w;
    gl_Position=a;across_=side;tint=mix(v.x>v.y?ICE:AMBER,vec3(1.),.45);
    power=strength*smoothstep(0.,4.,max(v.x,v.y));
  }`,
  fragment:/* glsl */`precision highp float;in float across_,power;in vec3 tint;out vec4 color;
  void main(){color=vec4(tint*power*smoothstep(1.,.2,min(abs(across_),1.)),1.);}`
}
const spark={
  vertex:shared+/* glsl */`
  in vec4 fill;
  out vec3 tint;out float power;
  uniform float pixels;
  void main(){
    float age=now-fill.y;
    vec2 h=lots(fill.x,fill.y);
    vec3 world=place(fill.x,fill.y,max(h.x,h.y));
    world.y+=.9;
    gl_Position=projectionMatrix*viewMatrix*vec4(world,1.);
    float d=distance(cameraPosition,world);
    float fresh=still>.5?.35:exp(-max(age,0.)*.10);
    tint=fill.w>.5?ICE:AMBER;
    power=(.30+2.6*fresh)*haze(d);
    // Area follows lots.
    gl_PointSize=pixels*sqrt(fill.z)*(3.2+4.5*fresh)*clamp(95./d,.35,2.6);
    if(age<0.||age>${(VISIBLE*.8).toFixed(1)}){gl_Position=vec4(2.,2.,2.,1.);gl_PointSize=0.;}
  }`,
  fragment:/* glsl */`precision highp float;in vec3 tint;in float power;out vec4 color;
  void main(){vec2 q=gl_PointCoord-.5;float d=length(q)*2.;
    float core=smoothstep(.26,.05,d),halo=pow(max(0.,1.-d),3.);
    float ray=max(0.,1.-abs(q.y)*42.)*pow(max(0.,1.-abs(q.x)*2.),2.);
    color=vec4((mix(tint,vec3(1.),.30)*core*1.9+tint*(halo*.8+ray*.7))*power,1.);}`
}

function geometry(columns:Record<string,[Float32Array,number]>,count:number,index?:Uint32Array){
  const g=new THREE.BufferGeometry()
  for(const [name,[data,size]] of Object.entries(columns))g.setAttribute(name,new THREE.BufferAttribute(data,size))
  if(index)g.setIndex(new THREE.BufferAttribute(index,1))
  else g.setDrawRange(0,count)
  return g
}
function sheet(xs:number[],rows:number[]){
  const n=xs.length,column=new Float32Array(n*rows.length),row=new Float32Array(n*rows.length)
  const index=new Uint32Array((n-1)*(rows.length-1)*6)
  rows.forEach((r,j)=>xs.forEach((x,i)=>{column[j*n+i]=x;row[j*n+i]=r}))
  let k=0
  for(let j=0;j<rows.length-1;j++)for(let i=0;i<n-1;i++){
    const a=j*n+i
    index.set([a,a+1,a+n,a+1,a+n+1,a+n],k);k+=6
  }
  return geometry({column:[column,1],row:[row,1]},0,index)
}

/** Renders one arm, or both side by side, into the same image. The total pixel count never changes. */
class Panes extends Pass{
  list:{scene:THREE.Scene,before:()=>void}[]=[]
  constructor(private camera:THREE.Camera){super();this.needsSwap=false}
  render(renderer:THREE.WebGLRenderer,_:THREE.WebGLRenderTarget,target:THREE.WebGLRenderTarget){
    const n=this.list.length,w=target.width/n
    target.scissorTest=true
    this.list.forEach(({scene,before},i)=>{
      target.viewport.set(i*w,0,w,target.height)
      target.scissor.set(i*w,0,w,target.height)
      before()
      renderer.setRenderTarget(target)
      renderer.clear()
      renderer.render(scene,this.camera)
    })
    target.scissorTest=false
    target.viewport.set(0,0,target.width,target.height)
    target.scissor.set(0,0,target.width,target.height)
  }
}

export type View=0|1|'split'
type Pose={x:number,y:number,z:number,yaw:number,pitch:number,distance:number}
const ease=(x:number)=>{const v=Math.min(1,Math.max(0,x));return v*v*(3-2*v)}
const blur=(xs:number[],r:number)=>xs.map((_,i)=>{
  let sum=0,n=0
  for(let k=Math.max(0,i-r);k<=Math.min(xs.length-1,i+r);k++){sum+=xs[k];n++}
  return sum/n
})

export class Landscape{
  renderer:THREE.WebGLRenderer
  camera=new THREE.PerspectiveCamera(36,1,1,1200)
  panes:number[]=[0]
  glide=true
  private scenes:THREE.Scene[]
  private uniforms:Record<string,THREE.IUniform>[]
  private composer:EffectComposer
  private pass:Panes
  private bloom:UnrealBloomPass
  private strength={value:0}
  private middle:number
  private centre:number[]
  private half:number[]
  private held:Pose|null=null
  private lands:THREE.Object3D[]=[]
  private detail:THREE.BufferGeometry[]=[]
  private home:{from:Pose,start:number}|null=null
  private last:Pose|null=null
  private size={width:1,height:1,ratio:1}
  private opening:number
  constructor(canvas:HTMLCanvasElement,private data:Recording,opening:number){
    this.opening=opening
    this.renderer=new THREE.WebGLRenderer({canvas,powerPreference:'high-performance',antialias:false})
    this.renderer.toneMapping=THREE.ACESFilmicToneMapping
    this.renderer.autoClear=false
    const {width,count,low,shock,first}=data
    // One camera path for both arms: it frames both arms' prices around each moment.
    const near=(f:(...v:number[])=>number)=>Array.from({length:count},(_,i)=>
      f(...data.arms.flatMap(a=>a.path.slice(Math.max(0,i-30),i+31).map(p=>p.last))))
    const smooth=(xs:number[])=>blur(blur(xs,24),24)
    const bottom=smooth(near(Math.min)),top=smooth(near(Math.max))
    this.middle=data.arms[0].path[shock[0]-first-1].last
    this.centre=bottom.map((v,i)=>((v+top[i])/2-this.middle)*scale.tick)
    this.half=bottom.map((v,i)=>Math.max(29,(top[i]-v)/2+13)*scale.tick)
    const range=(n:number)=>Array.from({length:n},(_,i)=>i)
    const xs=range((width-1)*COLUMNS+1).map(i=>i/COLUMNS)
    const land=sheet(xs,range(VISIBLE+2)),cut=sheet(xs,[1,0,-1])
    // Half as many columns. Still exact at every tick, for panes half as wide and for the reflection.
    const halves=xs.filter((_,i)=>i%2===0)
    const coarse=sheet(halves,range(VISIBLE+2)),under=sheet(halves,range(VISIBLE/2+1).map(i=>i*2))
    this.detail=[land,coarse]
    const strip=(name:string,values:number[])=>{
      const n=values.length,along=new Float32Array(n*2),side=new Float32Array(n*2),index=new Uint32Array((n-1)*6)
      values.forEach((v,i)=>{along.fill(v,i*2,i*2+2);side.set([-1,1],i*2);if(i<n-1)index.set([0,1,2,1,3,2].map(k=>k+i*2),i*6)})
      return geometry({[name]:[along,1],side:[side,1]},0,index)
    }
    const ribbon=strip('step_',range(VISIBLE*5).map(i=>i/5)),outline=strip('column',xs)
    const motes=(()=>{
      const n=width*VISIBLE,column=new Float32Array(n),row=new Float32Array(n)
      for(let k=0;k<n;k++){column[k]=k%width;row[k]=Math.floor(k/width)}
      return geometry({column:[column,1],row:[row,1]},n)
    })()
    const screen={value:new THREE.Vector2(1,1)},pixels={value:1},reach={value:1},still={value:0}
    this.uniforms=data.arms.map(arm=>{
      const texture=(array:Float32Array,w:number,h:number)=>{
        const t=new THREE.DataTexture(array,w,h,THREE.RGBAFormat,THREE.FloatType)
        t.needsUpdate=true
        return {value:t}
      }
      const path=new Float32Array(count*8)
      arm.path.forEach((p,i)=>path.set([p.last-low,p.bids?1:0,p.asks?1:0,0],i*4))
      // The same average as stream() in the shader, for turns with their full window.
      const flow=arm.path.map((p,i)=>{
        let sum=0,weight=0
        for(let k=Math.max(0,i-3);k<=Math.min(count-1,i+3);k++){
          const w=Math.abs(arm.path[k].last-p.last)<=5?4-Math.abs(k-i):0
          sum+=w*(arm.path[k].last-low);weight+=w
        }
        return sum/weight
      })
      flow.forEach((v,i)=>{
        const jump=Math.max(Math.abs((flow[i+1]??v)-v),Math.abs(v-(flow[i-1]??v)))
        path.set([v,1-ease((jump-5)/4)],(count+i)*4)
      })
      return {cells:texture(arm.cells,width,count),path:texture(path,count,2),now:{value:VISIBLE},
        width:{value:width},count:{value:count},scale:{value:new THREE.Vector3(scale.tick,scale.turn,scale.lot)},
        // The shared pre-shock price is the centre of both pictures.
        middle:{value:this.middle-low},offset:{value:low%10},screen,pixels,reach,still}
    })
    this.scenes=data.arms.map((arm,i)=>{
      const scene=new THREE.Scene()
      scene.background=new THREE.Color(.0030,.0052,.0105)
      const add=(kind:new(g:THREE.BufferGeometry,m:THREE.Material)=>THREE.Object3D,g:THREE.BufferGeometry,s:{vertex:string,fragment:string},
        extra:Record<string,THREE.IUniform>,options:THREE.ShaderMaterialParameters={})=>{
        const m=new THREE.ShaderMaterial({glslVersion:THREE.GLSL3,vertexShader:s.vertex,fragmentShader:s.fragment,
          uniforms:{...this.uniforms[i],...extra},side:THREE.DoubleSide,...options})
        const o=new kind(g,m)
        o.frustumCulled=false
        o.renderOrder=scene.children.length
        scene.add(o)
        return o
      }
      const light={transparent:true,blending:THREE.AdditiveBlending,depthWrite:false}
      const flags=(front:number,mirror:number)=>({front:{value:front},mirror:{value:mirror}})
      add(THREE.Mesh,under,ground,flags(0,1),{transparent:true,blending:THREE.NoBlending,polygonOffset:true,polygonOffsetFactor:3,polygonOffsetUnits:3})
      this.lands[i]=add(THREE.Mesh,land,ground,flags(0,0),{transparent:true,polygonOffset:true,polygonOffsetFactor:1,polygonOffsetUnits:1})
      add(THREE.Mesh,cut,ground,flags(1,0),{transparent:true})
      add(THREE.Points,motes,dust,{},light)
      // Faint where a ridge hides it, bright where it is in view.
      add(THREE.Mesh,ribbon,river,{through:{value:.07}},{...light,depthTest:false})
      add(THREE.Mesh,ribbon,river,{through:{value:1}},light)
      const fill=new Float32Array(arm.fills.flatMap(f=>[f.price-low,f.turn-first,f.lots,f.buy?1:0]))
      add(THREE.Points,geometry({fill:[fill,4],position:[new Float32Array(arm.fills.length*3),3]},arm.fills.length),spark,{},light)
      if(i===1)add(THREE.Mesh,outline,ghost,{before:{value:shock[0]-1-first},strength:this.strength},light)
      return scene
    })
    const target=new THREE.WebGLRenderTarget(1,1,{type:THREE.HalfFloatType,samples:4})
    this.composer=new EffectComposer(this.renderer,target)
    this.pass=new Panes(this.camera)
    this.bloom=new UnrealBloomPass(new THREE.Vector2(1,1),.55,.55,.32)
    this.composer.addPass(this.pass);this.composer.addPass(this.bloom);this.composer.addPass(new OutputPass())
  }
  /** Sparks keep one brightness and the opening glide is skipped. */
  calm(){this.glide=false;this.uniforms[0].still.value=1}
  show(view:View){
    this.panes=view==='split'?[0,1]:[view]
    for(const o of this.lands)(o as THREE.Mesh).geometry=this.detail[this.panes.length-1]
    this.frame()
  }
  resize(width:number,height:number,ratio:number){
    this.size={width,height,ratio}
    this.renderer.setPixelRatio(ratio)
    this.renderer.setSize(width,height,false)
    this.composer.setPixelRatio(ratio)
    this.composer.setSize(width,height)
    // Bloom works on a half-size image.
    this.bloom.setSize(width*ratio/2,height*ratio/2)
    this.frame()
  }
  private frame(){
    const {width,height,ratio}=this.size,split=this.panes.length>1
    this.camera.aspect=width/this.panes.length/height
    this.camera.fov=split?46:36
    this.camera.updateProjectionMatrix()
    this.uniforms[0].screen.value.set(width/this.panes.length*ratio,height*ratio)
    this.uniforms[0].pixels.value=ratio*height/900
  }
  /** Depends only on the turn and the window, never on which arm is shown. */
  private path(turn:number):Pose{
    const i=Math.min(this.data.count-1,Math.max(0,turn-this.data.first)),j=Math.min(this.data.count-1,Math.floor(i)+1),f=i-Math.floor(i)
    const at=(xs:number[])=>xs[Math.floor(i)]*(1-f)+xs[j]*f
    const g=this.glide?1-ease((turn-this.opening)/70):0,split=this.panes.length>1
    const spread=Math.tan(this.camera.fov*Math.PI/360)*this.camera.aspect
    const distance=(at(this.half)/spread+(split?26:16))*(1+.22*g)
    // Aim above the ground in proportion to distance, so the front edge keeps its place low in the frame.
    return {x:at(this.centre),y:distance*(split?.09:.115),z:split?-34:-20,yaw:.05-.34*g,pitch:(split?.62:.40)+.10*g,distance}
  }
  orbit(dx:number,dy:number,zoom=1){
    const p=this.held??={...this.last!}
    this.home=null
    p.yaw-=dx*.005
    p.pitch=Math.min(1.45,Math.max(.06,p.pitch+dy*.004))
    p.distance=Math.min(420,Math.max(30,p.distance*zoom))
  }
  reset(){
    if(this.held)this.home=this.glide?{from:this.held,start:performance.now()}:null
    this.held=null
  }
  get orbited(){return this.held!==null}
  draw(turn:number){
    let pose=this.held??this.path(turn)
    if(this.home){
      const k=ease((performance.now()-this.home.start)/700),{from}=this.home,to=pose
      pose=Object.fromEntries(Object.keys(to).map(n=>[n,from[n as keyof Pose]*(1-k)+to[n as keyof Pose]*k])) as Pose
      if(k>=1)this.home=null
    }
    this.last=pose
    const {x,y,z,yaw,pitch,distance}=pose
    this.camera.position.set(x+distance*Math.sin(yaw)*Math.cos(pitch),y+distance*Math.sin(pitch),z+distance*Math.cos(yaw)*Math.cos(pitch))
    this.camera.lookAt(x,y,z)
    this.camera.updateMatrixWorld()
    this.uniforms[0].reach.value=distance
    const [from,to]=this.data.shock
    // Full for the first half of the shock, gone by its end.
    this.strength.value=turn<from?0:.5*(1-ease((turn-(from+to)/2)/((to-from)/2)))
    this.pass.list=this.panes.map(arm=>({scene:this.scenes[arm],before:()=>{this.uniforms[arm].now.value=turn-this.data.first}}))
    this.composer.render()
  }
  /** Position inside a pane, 0 to 1 from its top left, of a price and height at the front edge. */
  project(price:number,lots:number,ahead=0){
    const v=new THREE.Vector3((price-this.middle)*scale.tick,lots*scale.lot,ahead).project(this.camera)
    return {x:(v.x+1)/2,y:(1-v.y)/2,visible:v.z<1}
  }
  /** Price at the middle of the current framing. */
  aim(turn:number){return this.middle+this.path(turn).x/scale.tick}
}
