//! Finite, in-memory artificial market. All operations run on the existing writer.
pub mod crisis;
mod strategy;
#[cfg(test)]
mod tests;
use std::{collections::VecDeque, io, time::{Instant,Duration}};
use exchange::{Command, Disposition, Report, accounts::Trader, multi::{Instrument,MultiSession,SYMBOLS}};
use serde::{Deserialize, Serialize};
use serde_json::{Value,json};
use strategy::{Ladder, Observation, Random};
use crate::worker::Writer;

pub const BASIS: [u32;3] = [500,130,580];

/// Opening balances of each agent, plus the maker behaviour that depends on them.
#[derive(Clone,Copy)]
pub struct Profile {
    pub cash: u128,
    pub units: u64,
    // Inventory skew is a fraction of opening units, so it shrinks as balances grow.
    scale: i64,
    ladder: bool,
}

pub const OLD: Profile = Profile { cash:500_000, units:40, scale:1, ladder:false };
pub const DEEP: Profile = Profile { cash:50_000_000, units:4000, scale:100, ladder:true };

const FAMILIES: [&str;6] = ["Maker","Momentum","Reversion","Noise","Fundamental","Taker"];

#[derive(Clone,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    seed: u32,
    counts: [u16;6],
    parameters: [u32;6],
    window: u32,
    skew: u32,
    max_lots: u32,
    horizon: u32,
    speed: u32,
}

impl Config {
    fn valid(&self) -> bool {
        let n: usize = self.counts.iter().map(|&n| n as usize).sum();
        let [spread, trend, z, noise, threshold, buy] = self.parameters;
        (1..=100).contains(&n) && (1..=20).contains(&spread)
            && (1..=100).contains(&trend) && (1..=500).contains(&z)
            && noise<=100 && (1..=100).contains(&threshold) && buy<=100
            && (2..=64).contains(&self.window) && self.skew<=20
            && (1..=100).contains(&self.max_lots) && (1..=10000).contains(&self.horizon)
            && (1..=100).contains(&self.speed)
    }
}

#[derive(Deserialize)]
#[serde(tag="action", rename_all="snake_case", deny_unknown_fields)]
pub enum Control {
    Start { config: Config },
    Prepare { config: Config },
    Speed { speed: u32 },
    Pause, Resume, Step, Stop,
}

struct Agent {
    id: Trader,
    family: usize,
    parameter: u32,
    size: u32,
    bias: i64,
    rng: Random,
    orders: u32,
    rejects: u32,
    fills: u64,
    peak: u128,
    drawdown: u128,
    curve: VecDeque<(u32,String)>,
    profile: Profile,
    ladder: Option<Ladder>,
}

#[derive(PartialEq,Debug,Clone,Copy)]
enum Mode { Idle, Running, Paused, Stopped, Complete }

pub struct Lab {
    mode: Mode,
    config: Option<Config>,
    turn: u32,
    order: Vec<usize>,
    schedule: Random,
    agents: Vec<Agent>,
    logs: VecDeque<Value>,
    due: Option<Instant>,
    profile: Profile,
}

fn push<T>(queue: &mut VecDeque<T>, item: T) {
    if queue.len()==120 { queue.pop_front(); }
    queue.push_back(item);
}

impl Lab {
    pub fn idle() -> Self {
        Self { mode:Mode::Idle, config:None, turn:0, order:vec![], schedule:Random(0),
               agents:vec![], logs:VecDeque::new(), due:None, profile:OLD }
    }

    fn prepare(&mut self, config: Config) {
        self.schedule = Random(u64::from(config.seed));
        for (family,&count) in config.counts.iter().enumerate() {
            for _ in 0..count {
                let i = self.agents.len();
                let mut rng = Random((u64::from(config.seed)<<32) | (i+1) as u64);
                let size = 1 + rng.draw(config.max_lots as u64) as u32;
                let bias = rng.draw(17) as i64 - 8;
                self.order.push(i);
                self.agents.push(Agent {
                    id: Trader::new(i as u64+3).unwrap(), family, size, bias, rng,
                    parameter:config.parameters[family], orders:0, rejects:0, fills:0,
                    peak:0, drawdown:0, curve:VecDeque::new(), profile:self.profile,
                    ladder:(self.profile.ladder && family==0).then(||Ladder::new(config.seed,i)),
                });
            }
        }
        self.config=Some(config);
    }

    fn schedule(&mut self) {
        self.due = (self.mode==Mode::Running).then(||
            Instant::now()+Duration::from_nanos(1_000_000_000/self.config.as_ref().unwrap().speed as u64));
    }

    pub fn deadline(&self) -> Option<Instant> { self.due }

    fn next(&mut self) -> (usize,Instrument) {
        let n = self.order.len();
        let slot = self.turn as usize % n;
        if slot==0 {
            for i in (1..n).rev() {
                let j = self.schedule.draw(i as u64+1) as usize;
                self.order.swap(i,j);
            }
        }
        self.turn+=1;
        let i=self.order[slot];
        let s=SYMBOLS[self.agents[i].rng.draw(3) as usize];
        (i,s)
    }

    // Record both sides even when the aggressor is a manual trader.
    pub fn observe(&mut self, owner: Trader, symbol: Instrument, command: Command, r: &Report) {
        for trade in &r.trades {
            if trade.maker_trader.get()>=3 {
                self.agents[trade.maker_trader.get() as usize-3].fills+=1;
            }
        }
        if owner.get()<3 { return; }
        let agent=&mut self.agents[owner.get() as usize-3];
        agent.fills+=r.trades.len() as u64;
        if !matches!(command,Command::Cancel{..}) {
            agent.orders+=1;
            if matches!(r.disposition,Disposition::Rejected(_)) { agent.rejects+=1; }
        }
        let action=match command {
            Command::Limit(o)=>format!("{:?} {} @ {}",o.side,o.lots.0,o.limit.0),
            Command::MarketBuy{lots,..}=>format!("Buy {} MKT",lots.0),
            Command::MarketSell{lots,..}=>format!("Sell {} MKT",lots.0),
            Command::Cancel{target,..}=>format!("Cancel #{target}"),
        };
        push(&mut self.logs,json!({"step":self.turn,"sequence":r.sequence.to_string(),
            "id":owner.to_string(),"symbol":symbol.symbol(),"action":action,
            "result":format!("{:?}",r.disposition),"fills":r.trades.len()}));
    }

    fn sample(&mut self, engine: &MultiSession) {
        for a in &mut self.agents {
            if let Some(eq)=engine.portfolio(a.id).unwrap().equity {
                a.peak=a.peak.max(eq);
                if a.peak>0 {
                    a.drawdown=a.drawdown.max((a.peak-eq)*10000/a.peak);
                }
                if a.curve.back().is_some_and(|r|r.0==self.turn) { a.curve.pop_back(); }
                push(&mut a.curve,(self.turn,eq.to_string()));
            }
        }
    }

    pub fn manual(&mut self, engine:&MultiSession) {
        if matches!(self.mode,Mode::Running|Mode::Paused) { self.sample(engine); }
    }

    pub fn view(&self,engine:&MultiSession) -> Value {
        let rows: Vec<_>=self.agents.iter().map(|a|{
            let p=engine.portfolio(a.id).unwrap();
            json!({"id":a.id.to_string(),"strategy":FAMILIES[a.family],"cap":a.size,
                "bias":a.bias,"parameter":a.parameter,"orders":a.orders,"rejects":a.rejects,
                "fills":a.fills,"curve":a.curve,"drawdown":a.curve.front().map(|_|a.drawdown.to_string()),
                "cash":p.cash.available.to_string(),"reserved":p.cash.held.to_string(),
                "inventory":p.positions.each_ref().map(|p|p.units.total().to_string()),
                "held":p.positions.each_ref().map(|p|p.units.held.to_string()),
                "realized":p.realized.to_string(),"unrealized":p.unrealized.map(|n|n.to_string()),
                "equity":p.equity.map(|n|n.to_string())})
        }).collect();
        let markets=SYMBOLS.map(|s|{
            let book=engine.book(s);
            let depth=|levels:&exchange::Levels|levels.values().flatten()
                .map(|o|u128::from(o.remaining)).sum::<u128>().to_string();
            let spread=book.asks().keys().next().zip(book.bids().keys().next_back())
                .map(|(a,b)|(a.0.get()-b.0.get()).to_string());
            let trades=engine.history(s);
            let mut sum=0i128;
            let mut squares=0i128;
            let mut n=0i128;
            for pair in trades.windows(2).rev().take(64) {
                let d=pair[1].ticks as i128-pair[0].ticks as i128;
                sum+=d; squares+=d*d; n+=1;
            }
            let sigma=(n>=2).then(||(((n*squares-sum*sum)*10000).isqrt()/n).to_string());
            json!({"symbol":s.symbol(),"last":engine.mark(s).map(|p|p.to_string()),
                "spread":spread,"bid":depth(book.bids()),"ask":depth(book.asks()),
                "sigma":sigma,"prints":trades.len()})
        });
        json!({"mode":format!("{:?}",self.mode),"step":self.turn,"config":self.config,
               "sequence":engine.sequence().to_string(),"agents":rows,"logs":self.logs,"markets":markets})
    }
}

impl Writer {
    pub fn control(&mut self, control:Control) -> io::Result<Result<(), &'static str>> {
        let Some(lab)=self.lab.as_mut() else { return Ok(Err("LabModeRequired")); };
        let run=matches!(control,Control::Start{..});
        match control {
            Control::Prepare{config}|Control::Start{config} if lab.mode==Mode::Idle=>{
                if !config.valid() {return Ok(Err("InvalidConfiguration"));}
                lab.prepare(config);
                lab.sample(&self.session.engine);
                lab.mode=if run {Mode::Running} else {Mode::Paused};
            }
            Control::Pause if lab.mode==Mode::Running=>lab.mode=Mode::Paused,
            Control::Resume if lab.mode==Mode::Paused=>lab.mode=Mode::Running,
            Control::Step if lab.mode==Mode::Paused=>return self.advance().map(Ok),
            Control::Stop if matches!(lab.mode,Mode::Paused|Mode::Running)=>
                return self.finish(Mode::Stopped).map(Ok),
            Control::Speed{speed} if matches!(lab.mode,Mode::Paused|Mode::Running)
                && (1..=100).contains(&speed)=>lab.config.as_mut().unwrap().speed=speed,
            _=>return Ok(Err("InvalidTransition")),
        }
        lab.schedule();
        Ok(Ok(()))
    }

    // Withdraw only live lab orders. Preserve human orders, queue priority and all fills.
    fn withdraw(&mut self, symbol:Instrument, who:Option<Trader>) -> io::Result<()> {
        let book=self.session.engine.book(symbol);
        let cancels:Vec<_>=book.bids().values().chain(book.asks().values()).flatten()
            .filter(|o|o.trader.get()>=3 && who.is_none_or(|id|id==o.trader))
            .map(|o|(o.trader,Trader::new(o.id).unwrap())).collect();
        for (trader,target) in cancels {
            self.automated(trader,symbol,Command::Cancel{trader,target})?;
        }
        Ok(())
    }

    fn finish(&mut self, mode:Mode)->io::Result<()> {
        for s in SYMBOLS {self.withdraw(s,None)?;}
        let lab=self.lab.as_mut().unwrap();
        lab.mode=mode;
        lab.schedule();
        Ok(())
    }

    pub fn advance(&mut self) -> io::Result<()> {
        let lab=self.lab.as_mut().unwrap();
        let (index,symbol)=lab.next();
        let owner=lab.agents[index].id;
        self.withdraw(symbol,Some(owner))?;
        let lab=self.lab.as_mut().unwrap();
        let config=lab.config.as_ref().unwrap();
        let agent=&mut lab.agents[index];
        let view=Observation::read(&self.session.engine,symbol,agent,config.window as usize);
        for command in agent.decide(symbol,view,config) {
            self.automated(owner,symbol,command)?;
        }
        let lab=self.lab.as_mut().unwrap();
        lab.sample(&self.session.engine);
        if lab.turn>=lab.config.as_ref().unwrap().horizon {
            self.finish(Mode::Complete)?;
        } else {
            lab.schedule();
        }
        Ok(())
    }
}
