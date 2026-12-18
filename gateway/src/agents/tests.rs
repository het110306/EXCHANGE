use super::*;
use crate::{session::Session,protocol::{Order,Intent},session::Request};

fn preset(n:u16,horizon:u32)->Config {
    Config{seed:1977, counts:[3,1,1,2,1,2].map(|x|x*(n/10)),
        parameters:[2,2,100,45,2,50],window:8,skew:3,max_lots:4,horizon,speed:20}
}

fn writer(config:Config)->Writer {
    let (session,log)=Session::open("--lab",None).unwrap();
    let mut w=Writer::new(session,log);
    w.control(Control::Prepare{config}).unwrap().unwrap();
    w
}

// Independently rebuild each commitment from the books, including manual orders.
pub(super) fn audit(w:&Writer) {
    let e=&w.session.engine;
    let mut cash=0;
    let mut units=[0;3];
    let mut held=[[0u128;4];103];
    let mut counts=[[0;3];103];
    for s in SYMBOLS {
        let b=e.book(s);
        for (bid,side) in [(true,b.bids()),(false,b.asks())] {
            for (p,q) in side {
                for o in q {
                    let i=o.trader.get() as usize;
                    counts[i][s as usize]+=1;
                    if i>=3 {assert!(counts[i][s as usize]<=2);}
                    if bid {held[i][3]+=o.remaining as u128*s.tick()*p.0.get() as u128;}
                    else {held[i][s as usize]+=o.remaining as u128;}
                }
            }
        }
    }
    for id in e.traders(){
        let p=e.portfolio(id).unwrap();
        cash+=p.cash.total();
        let holds=held[id.get() as usize];
        assert_eq!(p.cash.held,holds[3]);
        for (j,h) in p.positions.iter().enumerate(){
            units[j]+=h.units.total();
            assert_eq!(h.units.held,holds[j]);
        }
    }
    assert_eq!(cash,50_200_000);
    assert_eq!(units,[4020;3]);
}

#[test]
fn repeatability_and_reconciliation(){
    let mut a=writer(preset(10,600));
    let mut b=writer(preset(10,600));
    b.control(Control::Speed{speed:99}).unwrap().unwrap();
    for i in 0..600 {
        a.advance().unwrap(); b.advance().unwrap();
        audit(&a);
        if i%20==0 {assert_eq!(a.session.engine.canonical(),b.session.engine.canonical());}
    }
    b.control(Control::Speed{speed:1}).unwrap().unwrap_err();
    let la=a.lab.as_ref().unwrap();
    let lb=b.lab.as_mut().unwrap();
    lb.config.as_mut().unwrap().speed=20;
    assert_eq!(la.view(&a.session.engine),lb.view(&b.session.engine));
    assert_eq!(la.mode,Mode::Complete);
    for s in SYMBOLS {
        assert!(!a.session.engine.history(s).is_empty());
        assert!(a.session.engine.book(s).bids().is_empty()&&a.session.engine.book(s).asks().is_empty());
    }
    let mut changed=preset(10,600);changed.seed+=1;
    let mut c=writer(changed);
    for _ in 0..600 {c.advance().unwrap();}
    assert_ne!(a.session.engine.canonical(),c.session.engine.canonical());
}

#[test]
fn manual_fill_and_unfunded_agent(){
    let mut w=writer(preset(10,200));
    let owner=Trader::new(3).unwrap();
    let ask=|q:u32|Command::Limit(exchange::LimitOrder{trader:owner,side:exchange::Side::Sell,
        lots:exchange::Lots(q.try_into().unwrap()),limit:exchange::PriceTicks(500.try_into().unwrap())});
    w.automated(owner,Instrument::Alpha,ask(41)).unwrap();
    let buy=Command::MarketBuy{trader:owner,lots:exchange::Lots(1.try_into().unwrap()),
        budget_paise:500001.try_into().unwrap()};
    w.automated(owner,Instrument::Alpha,buy).unwrap();
    assert_eq!(w.lab.as_ref().unwrap().agents[0].rejects,2);
    w.automated(owner,Instrument::Alpha,ask(2)).unwrap();
    let req=Request{owner:Trader::new(1).unwrap(),intent:Intent::Order(Order::MarketBuy{
        symbol:"ALPHA".into(),request_id:"human".into(),lots:"1".into(),budget_paise:"2500".into()})};
    assert_eq!(w.submit(req.validate().unwrap()).unwrap().unwrap()["status"],"filled");
    assert_eq!(w.lab.as_ref().unwrap().agents[0].fills,1);
    audit(&w);
    w.control(Control::Stop).unwrap().unwrap();
    audit(&w);
    assert_eq!(w.session.engine.portfolio(owner).unwrap().positions[0].units.held,0);
}

#[test]
fn limits_and_lifecycle(){
    let mut c=preset(100,10);
    assert!(c.valid());
    c.counts[0]+=1;
    assert!(!c.valid());
    let mut w=writer(preset(50,10));
    for action in [Control::Step,Control::Resume,Control::Pause,Control::Step,Control::Stop] {
        w.control(action).unwrap().unwrap();
    }
    assert_eq!(w.lab.as_ref().unwrap().turn,2);
    assert!(w.lab.as_ref().unwrap().deadline().is_none());
    w.control(Control::Resume).unwrap().unwrap_err();
    audit(&w);
}

#[test]
fn bounded_long_run(){
    let mut w=writer(preset(100,10000));
    for i in 0..10000 {
        w.advance().unwrap();
        if i%100==0 {audit(&w);}
    }
    let lab=w.lab.as_ref().unwrap();
    assert_eq!(lab.mode,Mode::Complete);
    assert_eq!(lab.logs.len(),120);
    assert!(lab.agents.iter().all(|a|a.curve.len()<=120));
    assert!(w.session.engine.sequence()<=40600);
    audit(&w);
    println!("long run commands={} fills={}",w.session.engine.sequence(),
        SYMBOLS.map(|s|w.session.engine.history(s).len()).iter().sum::<usize>());
}

#[test]
#[ignore="explicit release performance measurement"]
fn performance(){
    for n in [10,50,100]{
        for trial in 1..=3 {
            let mut w=writer(preset(n,2001));
            let start=Instant::now();
            for _ in 0..2000 {w.advance().unwrap();}
            let ns=start.elapsed().as_nanos();
            let e=&w.session.engine;
            let fills:usize=SYMBOLS.iter().map(|&s|e.history(s).len()).sum();
            println!("trial,{n},{trial},{ns},{},{fills}",e.sequence());
            audit(&w);
        }
    }
}

#[test]
#[ignore="paired seed research experiment"]
fn inventory_experiment(){
    for seed in 1..=30 {
        for skew in [0,3] {
            let mut config=preset(10,600);
            config.seed=seed;
            config.skew=skew;
            let mut w=writer(config);
            for _ in 0..600 {w.advance().unwrap();}
            let exposure:u128=w.lab.as_ref().unwrap().agents.iter().take(3).map(|a|
                w.session.engine.portfolio(a.id).unwrap().positions.iter()
                    .map(|p|p.units.total().abs_diff(40)).sum::<u128>()).sum();
            println!("pair,{seed},{skew},{exposure}");
        }
    }
}
