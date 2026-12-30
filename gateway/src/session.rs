//! The durable unit is an authenticated intent plus its original receipt.
//! The token never enters the journal. Recovery derives the same idempotency index.
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::Path;

use exchange::accounts::Trader;
use exchange::journal::{Journal, Recorded};
use exchange::multi::{Instrument, MultiSession};
use exchange::Command;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{protocol::{self, Intent}, venue};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub owner: Trader,
    pub intent: Intent,
}

pub struct Entry {
    pub symbol: Instrument,
    pub command: Command,
    pub key: (Trader, String),
    input: String,
}

impl Request {
    pub fn validate(&self) -> Result<Entry, &'static str> {
        let (id, symbol, command) = self.intent.validate(self.owner)?;
        Ok(Entry { symbol, command, key: (self.owner, id), input: serde_json::to_string(self).unwrap() })
    }
}

pub struct Session {
    pub engine: MultiSession,
    cache: HashMap<(Trader, String), (String, Value)>,
}

pub enum Lookup {
    New,
    Repeat(Value),
    Conflict,
}

impl Session {
    pub fn open(mode: &str, path: Option<&Path>) -> io::Result<(Self, Option<Journal>)> {
        match (mode, path) {
            ("--lab", None) => Ok((Self { engine: venue::funded(100), cache: HashMap::new() }, None)),
            ("--memory", None) => Ok((Self::new(venue::DEMO)?, None)),
            ("--durable", Some(path)) => {
                let session = Self::new(venue::DEMO)?;
                let log = Journal::create(path, &session)?;
                Ok((session, Some(log)))
            }
            ("--resume", Some(path)) => {
                let (session, log) = Journal::open::<Self>(path, true, &mut io::sink())?;
                Ok((session, Some(log)))
            }
            _ => Err(io::Error::other("expected --lab | --memory | --durable FILE | --resume FILE")),
        }
    }

    /// Isolated deep-book venue. Only paired experiments can open one.
    pub fn deep(agents: u64) -> Self {
        Self { engine: venue::funded_with(agents, crate::agents::DEEP), cache: HashMap::new() }
    }

    pub fn lookup(&self, entry: &Entry) -> Lookup {
        match self.cache.get(&entry.key) {
            None => Lookup::New,
            Some((input, result)) if input == &entry.input => Lookup::Repeat(result.clone()),
            Some(_) => Lookup::Conflict,
        }
    }

    // A storage failure after process() is fatal to this private writer. Its tentative
    // state must never answer another read, acknowledge the request or reach a feed.
    pub fn commit(&mut self, entry: Entry, journal: Option<&mut Journal>) -> io::Result<(Value, exchange::Report)> {
        let report = self.engine.process(Ok((entry.symbol, entry.command)))
            .map_err(|_| io::Error::other("sequence exhausted"))?;
        let ack = protocol::receipt(&report, entry.symbol, &entry.key.1);
        if let Some(log) = journal {
            log.append(&entry.input, &serde_json::to_vec(&ack)?, self)?;
        }
        self.cache.insert(entry.key, (entry.input, ack.clone()));
        Ok((ack, report))
    }
}

impl Recorded for Session {
    fn new(mode: &str) -> io::Result<Self> {
        if mode != venue::DEMO {
            return Err(io::Error::other("incompatible gateway session"));
        }
        Ok(Self { engine: venue::demo(), cache: HashMap::new() })
    }

    fn mode(&self) -> &'static str { venue::DEMO }
    fn canonical(&self) -> String { self.engine.canonical() }

    fn handle(&mut self, line: &str, out: &mut impl Write) -> io::Result<()> {
        let request: Request = serde_json::from_str(line)?;
        let entry = request.validate().map_err(io::Error::other)?;
        if line != entry.input || !matches!(self.lookup(&entry), Lookup::New)
            || !self.engine.traders().any(|t| t == request.owner) {
            return Err(io::Error::other("invalid or repeated journal intent"));
        }
        let (ack, _) = self.commit(entry, None)?;
        serde_json::to_writer(out, &ack)?;
        Ok(())
    }
}
