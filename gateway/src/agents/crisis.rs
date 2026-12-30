//! Independent, pull-paced pairs. No feed, manual ingress or shared exchange state.
use super::*;
use crate::{session::Session,venue::Depth};
use exchange::{Lots,Side};

#[derive(Clone,Copy,Deserialize,Debug,PartialEq)]
pub enum Scenario { Flash, Withdrawal, Panic, Fundamental, Contagion, Breaker, Crash }

#[derive(Clone,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Design {
    scenario: Scenario,
    seed: u32,
    counts: [u16;6],
    baseline: u32,
    shock: u32,
    recovery: u32,
    intensity: u32,
    threshold: u32,
    halt: u32,
    skew: u32,
    // For sensitivity studies both arms receive the scenario, only skew differs.
    control_skew: Option<u32>,
}

impl Design {
    fn config(&self)->Option<Config> {
        if [self.baseline,self.shock,self.recovery,self.halt].iter().any(|v| !(1..=10000).contains(v))
            || !(1..=100).contains(&self.intensity) || !(1..=10000).contains(&self.threshold)
            || self.control_skew.is_some_and(|v|v>20) {return None;}
        let c=Config{seed:self.seed,counts:self.counts,parameters:[2,2,100,45,2,50],
            window:8,skew:self.skew,max_lots:4,horizon:self.baseline+self.shock+self.recovery,speed:1};
        c.valid().then_some(c)
    }
}

/// Opt-in deep ALPHA book. Kept beside Design, whose format is part of the published archive.
#[derive(Clone,Copy,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deep {
    // Percent of makers that leave ALPHA. Selling keeps its own intensity.
    withdraw: u32,
    #[serde(default)]
    levels: bool,
}

struct Arm {
    w: Writer,
    shock: Option<Scenario>,
    reference: Option<u32>,
    reopen: u32,
    events: Vec<(u32,String)>,
    deep: Option<Deep>,
    // Lowest bid of the ladder most recently placed by the first maker that stays.
    edge: Option<u32>,
}

impl Arm {
    fn new(config:Config,shock:Option<Scenario>)->io::Result<Self>{
        let (session,log)=Session::open("--lab",None)?;
        Self::prepare(Writer::new(session,log),config,shock,None)
    }

    fn deep(config:Config,shock:Option<Scenario>,deep:Deep)->io::Result<Self>{
        let agents=config.counts.iter().map(|&n|u64::from(n)).sum();
        let mut w=Writer::new(Session::deep(agents),None);
        w.lab.as_mut().unwrap().profile=DEEP;
        Self::prepare(w,config,shock,Some(deep))
    }

    fn prepare(mut w:Writer,config:Config,shock:Option<Scenario>,deep:Option<Deep>)->io::Result<Self>{
        w.control(Control::Prepare{config})?.unwrap();
        Ok(Self{w,shock,reference:None,reopen:0,events:vec![],deep,edge:None})
    }

    fn lab(&self)->&Lab { self.w.lab.as_ref().unwrap() }

    fn step(&mut self,d:&Design)->io::Result<Value>{
        use Scenario::*;
        let alpha=Instrument::Alpha;
        let (i,mut s)=self.w.lab.as_mut().unwrap().next();
        let t=self.lab().turn;
        let owner=self.lab().agents[i].id;
        let maker=self.lab().agents[i].family==0;
        let active=t>d.baseline && t<=d.baseline+d.shock;
        let shock=if active {self.shock} else {None};
        let leave=self.deep.map_or(d.intensity,|v|v.withdraw);
        let makers=(u32::from(d.counts[0])*leave).div_ceil(100) as usize;
        if t==d.baseline+1 {
            self.reference=self.w.session.engine.mark(alpha);
            self.events.push((t,format!("Window · {:?}",self.shock.unwrap_or(d.scenario))));
            if matches!(shock,Some(Withdrawal|Crash)) {
                for j in 0..makers {
                    self.w.withdraw(alpha,Some(self.lab().agents[j].id))?;
                }
                self.events.push((t,format!("{makers} makers offline")));
            }
        }
        if t==d.baseline+d.shock+1 {self.events.push((t,"Recovery".into()));}
        if self.reopen==t {
            self.reference=self.w.session.engine.mark(alpha);
            self.events.push((t,"ALPHA reopened".into()));
        }
        // Independent intervention draw. Always run the normal decision to preserve private RNG alignment.
        let selected=Random((u64::from(d.seed)<<32)^u64::from(t)^0xa12bfa19).draw(100)<d.intensity as u64;
        let forced=match shock {
            Some(Flash|Breaker|Contagion|Crash) if !maker && selected=>{
                s=alpha;
                // Raise cash elsewhere only when ALPHA losses breach this account's cash buffer.
                if shock==Some(Contagion) {
                    let e=&self.w.session.engine;
                    let p=e.portfolio(owner).unwrap();
                    if let Some((base,last))=self.reference.zip(e.mark(alpha)) {
                        let loss=u128::from(base.saturating_sub(last))*alpha.tick()*p.positions[0].units.total();
                        if loss>0 && p.cash.available<self.lab().agents[i].profile.cash+loss {
                            s=SYMBOLS[1+(t%2) as usize];
                            self.events.push((t,format!("#{} cash call · {}",owner,s.symbol())));
                        }
                    }
                }
                true
            }
            Some(Panic) => selected,
            _=>false,
        };
        self.w.withdraw(s,Some(owner))?;
        let lab=self.w.lab.as_mut().unwrap();
        let cfg=lab.config.as_ref().unwrap();
        let a=&mut lab.agents[i];
        let view=Observation::read(&self.w.session.engine,s,a,cfg.window as usize);
        let bias=a.bias;
        if shock==Some(Fundamental) && s==alpha && a.family==4 {
            a.bias-=i64::from(BASIS[0]*d.intensity/100);
        }
        let mut actions=a.decide(s,view,cfg);
        a.bias=bias;
        if forced {
            let q=if shock==Some(Panic){2}else{2+d.intensity/10};
            actions=vec![Command::MarketSell{trader:owner,lots:Lots(q.try_into().unwrap())}];
        }
        if matches!(shock,Some(Withdrawal|Crash)) && s==alpha && i<makers {actions.clear();}
        if self.deep.is_some() && s==alpha && i==makers && maker {
            self.edge=actions.iter().filter_map(|c|match c {
                Command::Limit(o) if o.side==Side::Buy=>Some(o.limit.0.get()),
                _=>None,
            }).min();
        }
        let requested:u32=if forced {actions.iter().map(|c|match c {
            Command::MarketSell{lots,..}=>lots.0.get(),
            _=>0,
        }).sum()} else {0};
        let mut fills=vec![];
        let (mut orders,mut rejects,mut blocked)=(0,0,0);
        for cmd in actions {
            // A halt permits withdrawals only. No order is queued for reopening.
            if s==alpha && t<self.reopen {blocked+=1;continue;}
            let e=&self.w.session.engine;
            let book=e.book(s);
            let buy=matches!(cmd,Command::MarketBuy{..}) || matches!(cmd,Command::Limit(o) if o.side==Side::Buy);
            let touch=if buy {book.asks().keys().next()} else {book.bids().keys().next_back()};
            let price=touch.map(|p|p.0.get());
            let before=e.history(s).len();
            let old=self.lab().agents[i].rejects;
            self.w.automated(owner,s,cmd)?;
            orders+=1;
            rejects+=self.lab().agents[i].rejects-old;
            let e=&self.w.session.engine;
            for f in &e.history(s)[before..] {
                fills.push((f.ticks,f.lots,price.unwrap(),buy));
            }
            if s==alpha && shock==Some(Breaker) && before<e.history(s).len() {
                let last=e.mark(alpha).unwrap();
                let base=*self.reference.get_or_insert(last);
                if u64::from(base.saturating_sub(last))*10000>=u64::from(base)*u64::from(d.threshold) {
                    self.reopen=t+d.halt+1;
                    self.events.push((t,format!("Halt @ {last} → {}",self.reopen)));
                }
            }
        }
        let e=&self.w.session.engine;
        let lab=self.w.lab.as_mut().unwrap();
        lab.sample(e);
        let equity:Option<u128>=lab.agents.iter().map(|a|e.portfolio(a.id).unwrap().equity).sum();
        let books=SYMBOLS.map(|k|{
            let b=e.book(k);
            let depth=|levels:&exchange::Levels|levels.values().flatten().map(|o|u64::from(o.remaining)).sum::<u64>();
            let spread=b.asks().keys().next().zip(b.bids().keys().next_back())
                .map(|(a,b)|a.0.get()-b.0.get());
            (e.mark(k),depth(b.bids()),depth(b.asks()),spread)
        });
        let levels=if self.deep.is_some_and(|v|v.levels) {
            let Depth{bids,asks}=Depth::read(e,alpha);
            json!([bids.into_iter().map(|(p,q)|(p,q as u64)).collect::<Vec<_>>(),
                   asks.into_iter().map(|(p,q)|(p,q as u64)).collect::<Vec<_>>()])
        } else {Value::Null};
        // Last observation precedes terminal cleanup so depth does not mechanically fall to zero.
        if t==lab.config.as_ref().unwrap().horizon {
            self.events.push((t,"Complete".into()));
            self.w.finish(Mode::Complete)?;
        }
        let mut row=json!({"books":books,"equity":equity.map(|v|v.to_string()),"asset":s as usize,
            "fills":fills,"orders":orders,"rejects":rejects,"blocked":blocked});
        if let Some(deep)=self.deep {
            let filled:u32=if forced {fills.iter().map(|f|f.1).sum()} else {0};
            row["forced"]=json!([requested,filled]);
            row["edge"]=json!(self.edge);
            if deep.levels {row["levels"]=levels;}
        }
        Ok(row)
    }

    fn block(&mut self,d:&Design,n:u32)->io::Result<Value>{
        self.events.clear();
        let rows=(0..n).map(|_|self.step(d)).collect::<io::Result<Vec<_>>>()?;
        let agents=self.lab().agents.iter().map(|a|{
            let p=self.w.session.engine.portfolio(a.id).unwrap();
            json!({"id":a.id.get(),"family":a.family,"orders":a.orders,"rejects":a.rejects,
              "inventory":p.positions.each_ref().map(|h|h.units.total() as u64),
              "realized":p.realized.to_string(),"unrealized":p.unrealized.map(|x|x.to_string()),
              "drawdown":a.curve.front().map(|_|a.drawdown as u32)})
        }).collect::<Vec<_>>();
        Ok(json!({"rows":rows,"events":self.events,"agents":agents}))
    }
}

pub struct Pair { id:String, design:Design, arms:[Arm;2] }

pub struct Request {
    id:String,
    offset:u32,
    design:Option<Design>,
    reset:bool,
}

/// The wire form. Without the extra key it means exactly what Request always meant.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    id:String,
    offset:u32,
    design:Option<Design>,
    #[serde(default)]
    reset:bool,
    deep:Option<Deep>,
}

pub fn submit(slot:&mut Option<Pair>,v:Input)->Result<Value,&'static str>{
    run_with(slot,Request{id:v.id,offset:v.offset,design:v.design,reset:v.reset},v.deep)
}

#[cfg(test)]
fn run(slot:&mut Option<Pair>,req:Request)->Result<Value,&'static str>{run_with(slot,req,None)}

fn run_with(slot:&mut Option<Pair>,req:Request,deep:Option<Deep>)->Result<Value,&'static str>{
    if deep.is_some() && req.design.is_none() {return Err("InvalidDesign");}
    if req.id.is_empty() || req.id.len()>64 {return Err("InvalidId");}
    if req.reset {
        if req.design.is_some() {return Err("InvalidReset");}
        if slot.as_ref().is_some_and(|p|p.id!=req.id) {return Err("DifferentRun");}
        *slot=None;
        return Ok(json!({"reset":true}));
    }
    if let Some(d)=req.design {
        if req.offset!=0 {return Err("InvalidOffset");}
        // A late duplicate of block zero must not rewind an active pair.
        if slot.as_ref().is_some_and(|p|p.id==req.id) {return Err("StaleRun");}
        let cfg=d.config().ok_or("InvalidDesign")?;
        let fits=match deep {
            None=>d.scenario!=Scenario::Crash,
            Some(v)=>(1..=100).contains(&v.withdraw) && d.control_skew.is_none()
                && matches!(d.scenario,Scenario::Crash|Scenario::Withdrawal),
        };
        if !fits {return Err("InvalidDesign");}
        let control=if d.control_skew.is_some(){Some(d.scenario)}
            else if matches!(d.scenario,Scenario::Breaker|Scenario::Crash) {Some(Scenario::Flash)} else {None};
        let mut c=cfg.clone();
        c.skew=d.control_skew.unwrap_or(c.skew);
        let open=|c,shock|match deep {Some(v)=>Arm::deep(c,shock,v),None=>Arm::new(c,shock)}.map_err(|_|"Setup");
        let arms=[open(c,control)?,open(cfg,Some(d.scenario))?];
        *slot=Some(Pair{id:req.id.clone(),design:d,arms});
    }
    let pair=slot.as_mut().ok_or("NoRun")?;
    let offset=pair.arms[0].lab().turn;
    if pair.id!=req.id || offset!=req.offset {return Err("StaleRun");}
    let n=(pair.design.config().unwrap().horizon-offset).min(100);
    let [a,b]=&mut pair.arms;
    let result=a.block(&pair.design,n).and_then(|x|b.block(&pair.design,n).map(|y|json!([x,y])));
    if result.is_err() || a.lab().mode==Mode::Complete {*slot=None;}
    result.map_err(|_|"SimulationStopped")
}

#[cfg(test)]
#[path="deep_tests.rs"]
mod deep_tests;

#[cfg(test)]
mod checks {
    use super::*;
    use super::super::tests::audit;
    use Scenario::*;

    fn design(scenario:Scenario)->Design{
        Design{scenario,seed:1,counts:[15,5,5,10,5,10],baseline:500,shock:200,recovery:600,
            threshold:60,halt:50,intensity:65,skew:3,control_skew:None}
    }

    #[test]
    fn shock_windows_conservation_and_halts(){
        for scenario in [Flash,Withdrawal,Panic,Fundamental,Contagion,Breaker] {
            let d=design(scenario);
            let mut a=Arm::new(d.config().unwrap(),Some(scenario)).unwrap();
            let mut b=Arm::new(d.config().unwrap(),None).unwrap();
            let mut changed=false;
            let mut blocks=0;
            let mut halt_cancels=0;
            for t in 1..=1300 {
                let halted=t<a.reopen;
                let before=a.w.session.engine.sequence();
                let r=a.step(&d).unwrap();
                let c=b.step(&d).unwrap();
                if t<=500 {assert_eq!(r,c);}
                if (501..=700).contains(&t) {
                    changed|=r!=c;
                    if scenario==Withdrawal {
                        let book=a.w.session.engine.book(Instrument::Alpha);
                        assert!(book.bids().values().chain(book.asks().values()).flatten()
                            .all(|o|o.trader.get()>=13));
                    }
                }
                if halted && r["asset"]==0 {
                    halt_cancels+=a.w.session.engine.sequence()-before;
                    assert_eq!(r["orders"],0);
                    assert_eq!(r["fills"],json!([]));
                }
                blocks+=r["blocked"].as_u64().unwrap();
                if t%13==0 {audit(&a.w);}
            }
            assert!(changed);
            if scenario==Breaker {
                assert!(blocks>0 && halt_cancels>0);
                assert!(a.events.contains(&(572,"ALPHA reopened".into())));
            } else {assert_eq!(blocks,0);}
            if scenario==Contagion {assert!(a.events.iter().any(|(_,s)|s.contains("cash call")));}
            assert!(a.events.contains(&(701,"Recovery".into())));
            assert_eq!(a.lab().mode,Mode::Complete);
            audit(&a.w);
            for s in SYMBOLS {
                let b=a.w.session.engine.book(s);
                assert!(b.bids().is_empty()&&b.asks().is_empty());
            }
        }
    }

    #[test]
    fn individual_drawdown_from_cash_and_stock(){
        let d=design(Flash);
        let mut a=Arm::new(d.config().unwrap(),Some(Flash)).unwrap();
        let mut history=vec![Vec::new();a.lab().agents.len()];
        for _ in 0..1300 {
            a.step(&d).unwrap();
            let e=&a.w.session.engine;
            for (agent,path) in a.lab().agents.iter().zip(&mut history) {
                let p=e.portfolio(agent.id).unwrap();
                if p.equity.is_none() {continue;}
                let mut value=p.cash.total();
                for s in SYMBOLS {
                    let q=p.positions[s as usize].units.total();
                    if q>0 {value+=q*s.tick()*u128::from(e.mark(s).unwrap());}
                }
                assert_eq!(value as i128-675200,p.realized+p.unrealized.unwrap());
                path.push(value);
            }
        }
        for (agent,path) in a.lab().agents.iter().zip(history) {
            let expected=path.iter().enumerate().map(|(i,v)|{
                let peak=*path[..=i].iter().max().unwrap();
                10000*(peak-v)/peak
            }).max().unwrap();
            assert_eq!(agent.drawdown,expected);
        }
    }

    #[test]
    fn cursor_validation_reset_and_replay(){
        let mut slot=None;
        let req=|offset,reset|Request{id:"one".into(),offset,reset,
            design:(offset==0 && !reset).then(||design(Panic))};
        let first=run(&mut slot,req(0,false)).unwrap();
        assert_eq!(run(&mut slot,req(0,false)).unwrap_err(),"StaleRun");
        run(&mut slot,req(99,false)).unwrap_err();
        assert_eq!(slot.as_ref().unwrap().arms[0].lab().turn,100);
        run(&mut slot,req(100,true)).unwrap();
        assert!(slot.is_none());
        assert_eq!(first,run(&mut slot,req(0,false)).unwrap());
        for t in 1..13 {run(&mut slot,req(100*t,false)).unwrap();}
        assert!(slot.is_none());
        let mut invalid=design(Flash);
        invalid.baseline=u32::MAX;
        assert!(invalid.config().is_none());
    }

    #[test]
    #[ignore="paired simulation resource profile"]
    fn profile_pair(){
        for n in [10,50,100] {
            let mut d=design(Breaker);
            d.counts=[3,1,1,2,1,2].map(|v|v*n/10);
            d.recovery=9300;
            let mut a=Arm::new(d.config().unwrap(),Some(Breaker)).unwrap();
            let mut b=Arm::new(d.config().unwrap(),Some(Flash)).unwrap();
            let mut elapsed=0;
            let mut bytes=0;
            for i in 1..=100 {
                let start=Instant::now();
                let data=[a.block(&d,100).unwrap(),b.block(&d,100).unwrap()];
                let payload=serde_json::to_vec(&data).unwrap();
                elapsed+=start.elapsed().as_micros();
                bytes+=payload.len();
                if [1,10,50,99,100].contains(&i){
                    let e=&a.w.session.engine;
                    let now=Instant::now();
                    for _ in 0..500 {std::hint::black_box(e.clone());}
                    let clone=now.elapsed().as_nanos()/500;
                    println!("profile,{n},{},{elapsed},{bytes},{},{clone}",i*100,e.sequence());
                    audit(&a.w);audit(&b.w);
                }
            }
        }
    }
}
