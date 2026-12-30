//! Deep-book experiment checks. Development uses seed 1977, never the hero seed.
use super::*;
use super::super::strategy::Ladder;
use Scenario::*;

fn design(scenario:Scenario,seed:u32,windows:[u32;3])->Design {
    Design{scenario,seed,counts:[15,5,5,10,5,10],baseline:windows[0],shock:windows[1],recovery:windows[2],
        threshold:60,halt:50,intensity:65,skew:3,control_skew:None}
}

fn arm(d:&Design,shock:Option<Scenario>)->Arm {
    Arm::deep(d.config().unwrap(),shock,Deep{withdraw:90,levels:true}).unwrap()
}

// Rebuild every hold from the books and compare totals with the opening balances.
fn conserve(a:&Arm,agents:u128) {
    let e=&a.w.session.engine;
    let mut held:std::collections::BTreeMap<Trader,[u128;4]>=Default::default();
    for s in SYMBOLS {
        let b=e.book(s);
        for (p,q) in b.bids() {for o in q {
            held.entry(o.trader).or_default()[3]+=u128::from(o.remaining)*s.tick()*u128::from(p.0.get());
        }}
        for o in b.asks().values().flatten() {held.entry(o.trader).or_default()[s as usize]+=u128::from(o.remaining);}
    }
    let (mut cash,mut units)=(0,[0;3]);
    for id in e.traders() {
        let p=e.portfolio(id).unwrap();
        let h=held.remove(&id).unwrap_or_default();
        cash+=p.cash.total();
        assert_eq!(p.cash.held,h[3]);
        for (j,x) in p.positions.iter().enumerate() {
            units[j]+=x.units.total();
            assert_eq!(x.units.held,h[j]);
        }
    }
    assert!(held.is_empty());
    // Two unused human accounts hold 100,000 paise each and 20 units between them.
    assert_eq!(cash,200_000+agents*DEEP.cash);
    assert_eq!(units,[20+agents*u128::from(DEEP.units);3]);
}

fn check(windows:[u32;3],seed:u32) {
    let d=design(Crash,seed,windows);
    let [base,shock,_]=windows;
    // Neither, selling only, withdrawal only, both.
    let mut arms=[None,Some(Flash),Some(Withdrawal),Some(Crash)].map(|s|arm(&d,s));
    let mut requested=0;
    let mut survivor=false;
    for t in 1..=windows.iter().sum() {
        let rows=arms.each_mut().map(|a|a.step(&d).unwrap());
        for (a,r) in arms.iter().zip(&rows) {
            conserve(a,50);
            assert_eq!(r["rejects"],0);
            for side in 0..2 {
                let total:u64=r["levels"][side].as_array().unwrap().iter().map(|v|v[1].as_u64().unwrap()).sum();
                assert_eq!(total,r["books"][0][1+side].as_u64().unwrap());
            }
        }
        if t<=base {assert!(rows.iter().all(|r|r==&rows[0]),"baseline diverged at {t}");}
        assert_eq!(rows[1]["forced"][0],rows[3]["forced"][0]);
        assert_eq!(rows[1]["asset"],rows[3]["asset"]);
        assert_eq!((&rows[0]["forced"],&rows[2]["forced"]),(&json!([0,0]),&json!([0,0])));
        requested+=rows[1]["forced"][0].as_u64().unwrap();
        for a in &arms[1..] {assert_eq!(a.lab().order,arms[0].lab().order);}
        if t>base && t<=base+shock {
            for a in &arms[2..] {
                let b=a.w.session.engine.book(Instrument::Alpha);
                let owners=b.bids().values().chain(b.asks().values()).flatten().map(|o|o.trader.get());
                for id in owners {assert!(id>=17);survivor|=id==17;}
            }
        }
    }
    assert!(requested>0 && survivor);
    assert!(arms.iter().all(|a|a.lab().mode==Mode::Complete));
}

#[test]
fn four_cases_conserve_align_and_withdraw() {check([400,60,40],1977);}

#[test]
#[ignore="full-length windows, run in release"]
fn four_cases_at_full_length() {check([2000,200,600],1977);}

#[test]
fn deep_replay_is_exact_and_seeded() {
    let block=|seed|{
        let d=design(Crash,seed,[150,30,20]);
        let mut a=arm(&d,Some(Crash));
        a.block(&d,200).unwrap()
    };
    assert_eq!(block(1977),block(1977));
    assert_ne!(block(1977),block(1978));
}

#[test]
fn ladder_is_varied_bounded_and_state_independent() {
    let mut a=Ladder::new(1977,0);
    let mut b=Ladder::new(1977,0);
    let id=Trader::new(3).unwrap();
    let sizes=|v:&[Command]|v.iter().map(|c|match c {Command::Limit(o)=>o.lots.0.get(),_=>panic!()}).collect::<Vec<_>>();
    let x=a.quote(id,500,2);
    assert_eq!(x.len(),96);
    let s=sizes(&x);
    assert!(s.iter().collect::<std::collections::BTreeSet<_>>().len()>10);
    assert!(s.iter().map(|&v|u64::from(v)).sum::<u64>()<DEEP.units);
    // Near the price floor bids are skipped, yet the following ladder draws the same sizes.
    assert_eq!(b.quote(id,10,2).len(),48+8);
    assert_eq!(sizes(&a.quote(id,500,2)),sizes(&b.quote(id,480,2)));
}

#[test]
fn deep_is_explicit_and_adds_nothing_when_absent() {
    let input=|scenario:&str,deep:Value|{
        let mut v=json!({"id":"x","offset":0,"design":{"scenario":scenario,"seed":3,"counts":[15,5,5,10,5,10],
            "baseline":50,"shock":10,"recovery":10,"intensity":65,"threshold":60,"halt":50,"skew":3}});
        if !deep.is_null() {v["deep"]=deep;}
        serde_json::from_value::<Input>(v).unwrap()
    };
    for (s,v) in [("Crash",Value::Null),("Flash",json!({"withdraw":90})),("Crash",json!({"withdraw":0}))] {
        assert_eq!(submit(&mut None,input(s,v)).unwrap_err(),"InvalidDesign");
    }
    let old=submit(&mut None,input("Flash",Value::Null)).unwrap();
    assert_eq!(old[0]["rows"][0].as_object().unwrap().len(),7);
    let deep=submit(&mut None,input("Crash",json!({"withdraw":90}))).unwrap();
    assert_eq!(deep[0]["rows"][0].as_object().unwrap().len(),9);
}

// The plan's acceptance gates. Stops at the last warm-up turn, so no shock is ever run.
#[test]
#[ignore="30-seed warm-up gates, run in release before any crash"]
fn baseline_gates() {
    let run=|seed:u32|{
        let d=design(Crash,seed,[2000,200,600]);
        let mut a=arm(&d,None);
        let (mut levels,mut low,mut high)=(usize::MAX,u64::MAX,0);
        for t in 1..=2000 {
            let r=a.step(&d).unwrap();
            assert_eq!(r["rejects"],0,"seed {seed} turn {t}");
            if t<=1700 {continue;}
            for side in 0..2 {
                levels=levels.min(r["levels"][side].as_array().unwrap().len());
                let lots=r["books"][0][1+side].as_u64().unwrap();
                low=low.min(lots);
                high=high.max(lots);
            }
        }
        let book=a.w.session.engine.book(Instrument::Alpha);
        let mut makers=[[false;15];2];
        for (side,x) in [book.bids(),book.asks()].into_iter().enumerate() {
            for o in x.values().flatten() {
                if o.trader.get()<18 {makers[side][o.trader.get() as usize-3]=true;}
            }
        }
        (seed,levels,low,high,makers.iter().flatten().filter(|&&v|v).count())
    };
    let mut rows:Vec<_>=std::thread::scope(|s|{
        let jobs:Vec<_>=(0..6).map(|k|s.spawn(move ||(1..=30).filter(|n|n%6==k).map(run).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j|j.join().unwrap()).collect()
    });
    rows.sort();
    println!("seed,min_levels,min_lots,max_lots,maker_sides_of_30");
    for r in &rows {println!("{},{},{},{},{}",r.0,r.1,r.2,r.3,r.4);}
    for (_,levels,low,high,makers) in rows {
        assert!(levels>=40 && low>=1000 && high<=10000 && makers==30);
    }
}
