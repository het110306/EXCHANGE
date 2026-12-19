use exchange::journal::{Journal, Recorded};
use std::io::{self, Write};

struct Echo;
impl Recorded for Echo {
    fn new(_: &str) -> io::Result<Self> { Ok(Self) }
    fn mode(&self) -> &'static str { "echo" }
    fn canonical(&self) -> String { String::new() }
    fn handle(&mut self, input: &str, out: &mut impl Write) -> io::Result<()> {
        out.write_all(input.as_bytes())
    }
}

#[test]
fn rejected_record_does_not_poison_replay_or_advance_the_chain() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("exchange-echo-{}.journal", std::process::id()));
    let mut log = Journal::create(&path, &Echo)?;
    for invalid in ["", "   ", "a\nb"] {
        assert_eq!(log.append(invalid, b"", &Echo).unwrap_err().kind(), io::ErrorKind::InvalidData);
    }
    log.append("valid", b"valid", &Echo)?;
    drop(log);
    let mut replay = Vec::new();
    Journal::open::<Echo>(&path, false, &mut replay)?;
    assert_eq!(replay, b"valid");
    std::fs::remove_file(path)
}
