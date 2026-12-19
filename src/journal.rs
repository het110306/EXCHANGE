//! One newline-committed V1 transaction per record, protected by a chained checksum.
use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Seek, SeekFrom, Write};
use std::path::Path;

/// Adapters define deterministic inputs, outputs and the canonical state to verify.
/// A mode must reject incompatible headers before recovery can repair a tail.
pub trait Recorded: Sized {
    fn new(mode: &str) -> io::Result<Self>;
    fn mode(&self) -> &'static str;
    fn canonical(&self) -> String;
    fn handle(&mut self, input: &str, out: &mut impl Write) -> io::Result<()>;
}

fn invalid(reason: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason.into())
}

// FNV-1a is an accidental-damage fingerprint. It provides no authentication.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, &b|
        (hash ^ u64::from(b)).wrapping_mul(0x100000001b3))
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 15) as usize] as char);
    }
    out
}

fn command(encoded: &str) -> io::Result<String> {
    if encoded.len() % 2 != 0 || !encoded.is_ascii() {
        return Err(invalid("invalid command encoding"));
    }
    let bytes = (0..encoded.len()).step_by(2)
        .map(|i| u8::from_str_radix(&encoded[i..i+2], 16).map_err(|_| invalid("bad hex")))
        .collect::<io::Result<Vec<_>>>()?;
    let s = String::from_utf8(bytes).map_err(|_| invalid("invalid UTF-8"))?;
    if s.contains('\n') || s.trim().is_empty() {
        return Err(invalid("invalid recorded request"));
    }
    Ok(s)
}

pub struct Journal {
    file: File,
    count: u64,
    chain: u64,
}

impl Journal {
    pub fn create(path: &Path, session: &impl Recorded) -> io::Result<Self> {
        let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
        file.try_lock()?;
        let header = format!("EXCHANGE/1 {}\n", session.mode());
        file.write_all(header.as_bytes())?;
        file.sync_all()?;
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        File::open(parent)?.sync_all()?;
        Ok(Self { file, count: 0, chain: checksum(header.as_bytes()) })
    }

    fn row(&self, input: &str, events: &[u8], session: &impl Recorded) -> (String, u64) {
        let state = checksum(session.canonical().as_bytes());
        let body = format!("V1 {} {:016x} {state:016x} {} {}",
                           self.count + 1, self.chain, hex(input.as_bytes()), hex(events));
        let hash = checksum(body.as_bytes());
        (format!("{body} {hash:016x}\n"), hash)
    }

    pub fn append(&mut self, input: &str, events: &[u8], session: &impl Recorded) -> io::Result<()> {
        // Match the replay grammar even for library callers outside the CLI.
        if input.contains('\n') || input.trim().is_empty() {
            return Err(invalid("invalid recorded request"));
        }
        let (row, hash) = self.row(input, events, session);
        self.file.write_all(row.as_bytes())?;
        self.file.sync_all()?;
        self.count += 1;
        self.chain = hash;
        Ok(())
    }

    pub fn summary(&self, session: &impl Recorded) {
        eprintln!("records={} state={:016x} chain={:016x}", self.count,
                  checksum(session.canonical().as_bytes()), self.chain);
    }

    pub fn open<S: Recorded>(path: &Path, resume: bool, out: &mut impl Write) -> io::Result<(S, Self)> {
        let mut reader = BufReader::new(OpenOptions::new().read(true).write(resume).open(path)?);
        if resume {
            reader.get_ref().try_lock()?;
        } else {
            reader.get_ref().try_lock_shared()?;
        }
        let mut header = String::new();
        reader.read_line(&mut header)?;
        let mode = header.strip_prefix("EXCHANGE/1 ").and_then(|s| s.strip_suffix('\n'))
            .ok_or_else(|| invalid("unsupported or damaged journal header"))?;
        let mut session = S::new(mode)?;
        let mut count = 0u64;
        let mut chain = checksum(header.as_bytes());
        let mut good = header.len() as u64;
        let mut row = Vec::new();
        loop {
            row.clear();
            if reader.read_until(b'\n', &mut row)? == 0 {
                break;
            }
            if !row.ends_with(b"\n") {
                if !resume {
                    return Err(invalid(format!("incomplete final record after {count} verified records")));
                }
                eprintln!("Discarding {} uncommitted trailing bytes", row.len());
                reader.get_ref().set_len(good)?;
                reader.get_ref().sync_all()?;
                break;
            }
            let fail = || invalid(format!("record {} failed schema, chain or checksum", count + 1));
            let text = std::str::from_utf8(&row[..row.len()-1]).map_err(|_| fail())?;
            let (body, digest) = text.rsplit_once(' ').ok_or_else(fail)?;
            let hash = checksum(body.as_bytes());
            let fields: Vec<_> = body.split(' ').collect();
            let ["V1", number, prior, state, input, events] = fields.as_slice() else {
                return Err(fail());
            };
            if digest != format!("{hash:016x}") || *prior != format!("{chain:016x}")
                || *number != (count + 1).to_string() {
                return Err(fail());
            }
            let input = command(input)?;
            let mut result = Vec::new();
            session.handle(&input, &mut result)?;
            if *events != hex(&result) || *state != format!("{:016x}", checksum(session.canonical().as_bytes())) {
                return Err(invalid(format!("record {} outcome or state diverged", count + 1)));
            }
            if !resume {
                out.write_all(&result)?;
            }
            chain = hash;
            count += 1;
            good += row.len() as u64;
        }
        let mut file = reader.into_inner();
        // A complete row could have survived a kill just before its original sync.
        // Make recovered results durable before serving any duplicate requests.
        if resume {
            file.sync_all()?;
        }
        file.seek(SeekFrom::End(0))?;
        Ok((session, Self { file, count, chain }))
    }
}
