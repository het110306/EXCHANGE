//! Only this thread can see the mutable exchange. Neither socket backpressure nor
//! a dropped reply channel may cancel a command once the FIFO has accepted it.
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, atomic::{AtomicU64, Ordering::Relaxed}};
use std::time::Instant;
use exchange::accounts::Trader;
use exchange::journal::Journal;
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc, oneshot};

use crate::protocol::{account, portfolio, market, snapshot};
use crate::session::{Entry, Lookup, Session};
use crate::venue::Depth;

const CAPACITY: usize = 128;
const RETAIN: usize = 64;
type Job = Box<dyn FnOnce(&mut Writer) -> io::Result<()> + Send>;

#[derive(Clone)]
pub struct Queue {
    tx: mpsc::Sender<Job>,
    full: Arc<AtomicU64>,
}

pub struct Writer {
    pub session: Session,
    log: Option<Journal>,
    feeds: HashMap<Trader, broadcast::Sender<Arc<str>>>,
    duplicates: u64,
    conflicts: u64,
    gaps: u64,
    started: Instant,
    initial_seq: u64,
    service_ns: u128,
}

#[derive(Debug, PartialEq)]
pub enum Failure { Busy, Stopped, Conflict }

impl Queue {
    pub fn start(session: Session, log: Option<Journal>) -> io::Result<Self> {
        let (tx, mut rx) = mpsc::channel::<Job>(CAPACITY);
        std::thread::Builder::new().name("sequencer".into()).spawn(move || {
            let mut writer = Writer::new(session, log);
            while let Some(job) = rx.blocking_recv() {
                if let Err(error) = job(&mut writer) {
                    eprintln!("sequencer stopped, recovery required: {error}");
                    break;
                }
            }
        })?;
        Ok(Self { tx, full: Arc::default() })
    }

    pub async fn run<T: Send + 'static>(&self,
        job: impl FnOnce(&mut Writer) -> io::Result<T> + Send + 'static,
    ) -> Result<T, Failure> {
        let (reply, wait) = oneshot::channel();
        self.tx.try_send(Box::new(move |writer| {
            let result = job(writer)?;
            let _ = reply.send(result);
            Ok(())
        })).map_err(|e| match e {
            mpsc::error::TrySendError::Full(_) => {
                self.full.fetch_add(1, Relaxed);
                Failure::Busy
            }
            mpsc::error::TrySendError::Closed(_) => Failure::Stopped,
        })?;
        wait.await.map_err(|_| Failure::Stopped)
    }

    pub async fn subscribe(&self, owner: Trader, gap: bool) -> Result<Feed, Failure> {
        self.run(move |w| Ok(w.subscribe(owner, gap))).await
    }
}

pub struct Feed {
    pub snapshot: Value,
    pub updates: broadcast::Receiver<Arc<str>>,
}

impl Writer {
    fn new(session: Session, log: Option<Journal>) -> Self {
        let feeds = session.engine.traders().map(|t| (t, broadcast::channel(RETAIN).0)).collect();
        let initial_seq = session.engine.sequence();
        Self { session, log, feeds, duplicates: 0, conflicts: 0, gaps: 0,
               started: Instant::now(), initial_seq, service_ns: 0 }
    }

    fn subscribe(&mut self, owner: Trader, gap: bool) -> Feed {
        if gap { self.gaps += 1; }
        // No other command can run between obtaining this view and subscribing.
        Feed { snapshot: snapshot(&self.session.engine, owner), updates: self.feeds[&owner].subscribe() }
    }

    pub fn submit(&mut self, entry: Entry) -> io::Result<Result<Value, Failure>> {
        match self.session.lookup(&entry) {
            Lookup::Repeat(value) => {
                self.duplicates += 1;
                return Ok(Ok(value));
            }
            Lookup::Conflict => {
                self.conflicts += 1;
                return Ok(Err(Failure::Conflict));
            }
            Lookup::New => {}
        }
        let started = Instant::now();
        let symbol = entry.symbol;
        let before = self.feeds.values().any(|tx| tx.receiver_count() > 0)
            .then(|| Depth::read(&self.session.engine, symbol));
        let ack = self.session.commit(entry, self.log.as_mut())?;
        if let Some(old) = before {
            let engine = &self.session.engine;
            let market = market(engine, symbol, old, &ack);
            for (&owner, tx) in &self.feeds {
                if tx.receiver_count() == 0 { continue; }
                let update = json!({"type":"update", "sequence":ack["sequence"], "market":market,
                                    "account":account(engine, owner), "portfolio":portfolio(engine, owner)});
                let _ = tx.send(update.to_string().into());
            }
        }
        self.service_ns += started.elapsed().as_nanos();
        Ok(Ok(ack))
    }

    pub fn health(&self, queue: &Queue) -> Value {
        let sequence = self.session.engine.sequence();
        let count = sequence - self.initial_seq;
        let subscribers: usize = self.feeds.values().map(|s| s.receiver_count()).sum();
        json!({"status":"ok", "sequence":sequence.to_string(),
               "mode":if self.log.is_some() {"durable"} else {"memory"},
               "uptime_ms":self.started.elapsed().as_millis().to_string(),
               "processed":count.to_string(),
               "mean_service_ns":self.service_ns.checked_div(count.into()).map(|t| t.to_string()),
               "queue_capacity":CAPACITY.to_string(),
               "queue_depth":(CAPACITY - queue.tx.capacity()).to_string(),
               "queue_full":queue.full.load(Relaxed).to_string(),
               "duplicates":self.duplicates.to_string(), "conflicts":self.conflicts.to_string(),
               "subscribers":subscribers.to_string(), "resyncs":self.gaps.to_string()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{protocol::Intent, session::Request};

    fn session() -> Session {
        Session::open("--memory", None).unwrap().0
    }

    fn entry(i: usize) -> Entry {
        let intent = Intent::Order(serde_json::from_value(json!({
            "request_id":i.to_string(), "kind":"limit", "symbol":"BETA",
            "side":"buy", "ticks":"1", "lots":"1"
        })).unwrap());
        Request { owner: Trader::new(1).unwrap(), intent }.validate().unwrap()
    }

    #[tokio::test]
    async fn full_queue_refuses_admission_without_running_job() {
        let (tx, mut rx) = mpsc::channel::<Job>(1);
        let q = Queue { tx, full: Arc::default() };
        q.tx.try_send(Box::new(|_| Ok(()))).unwrap();
        let result = q.run(|w| w.submit(entry(1))).await;
        assert_eq!(result, Err(Failure::Busy));
        assert_eq!(q.full.load(Relaxed), 1);
        let mut writer = Writer::new(session(), None);
        rx.recv().await.unwrap()(&mut writer).unwrap();
        assert!(rx.try_recv().is_err());
        assert_eq!(writer.session.engine.sequence(), 0);
    }

    #[tokio::test]
    async fn stalled_consumer_gets_gap_and_fresh_cut() {
        let queue = Queue::start(session(), None).unwrap();
        let owner = Trader::new(1).unwrap();
        let mut old = queue.subscribe(owner, false).await.unwrap();
        for i in 0..=RETAIN {
            queue.run(move |w| w.submit(entry(i))).await.unwrap().unwrap();
        }
        assert!(matches!(old.updates.recv().await, Err(broadcast::error::RecvError::Lagged(1))));
        let mut fresh = queue.subscribe(owner, true).await.unwrap();
        assert_eq!(fresh.snapshot["sequence"], (RETAIN+1).to_string());
        assert_eq!(fresh.snapshot["books"][1]["bids"][0]["lots"], (RETAIN+1).to_string());
        queue.run(|w| w.submit(entry(RETAIN+1))).await.unwrap().unwrap();
        let next: Value = serde_json::from_str(&fresh.updates.recv().await.unwrap()).unwrap();
        assert_eq!(next["sequence"], (RETAIN+2).to_string());
    }

    #[tokio::test]
    async fn writer_failure_closes_queue_and_drops_unpublished_state() {
        let queue = Queue::start(session(), None).unwrap();
        let mut feed = queue.subscribe(Trader::new(1).unwrap(), false).await.unwrap();
        let failed = queue.run(|w| {
            w.session.commit(entry(1), None)?;
            Err::<(), _>(io::Error::other("simulated sync failure"))
        }).await;
        assert_eq!(failed, Err(Failure::Stopped));
        assert_eq!(queue.run(|w| Ok(w.session.engine.sequence())).await, Err(Failure::Stopped));
        assert!(matches!(feed.updates.recv().await, Err(broadcast::error::RecvError::Closed)));
    }
}
