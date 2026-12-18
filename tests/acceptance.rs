//! Each hand-written transcript has input lines prefixed with '>'.
use std::io::Write;
use std::process::{Command, Stdio};

fn check(case: &str) {
    let transcript = include_str!("cases.txt")
        .split("\n\n")
        .chain(include_str!("cancel.txt").split("\n\n"))
        .chain(include_str!("market.txt").split("\n\n"))
        .chain(include_str!("regression.txt").split("\n\n"))
        .find(|block| block.lines().next() == Some(case))
        .expect("missing acceptance transcript");
    let mut input = String::new();
    let mut expected = String::new();
    for line in transcript.lines().skip(1) {
        if let Some(command) = line.strip_prefix('>') {
            input.push_str(command);
            input.push('\n');
        } else {
            expected.push_str(line);
            expected.push('\n');
        }
    }
    if case == "[A5]" {
        assert_eq!(input, include_str!("../examples/demo.txt"));
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_exchange"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
}

#[test]
fn a1_non_crossing() {
    check("[A1]");
}

#[test]
fn a2_exact_match() {
    check("[A2]");
}

#[test]
fn a3_best_ask() {
    check("[A3]");
}

#[test]
fn a4_best_bid() {
    check("[A4]");
}

#[test]
fn a5_demo() {
    check("[A5]");
}

#[test]
fn a6_partial_maker_keeps_priority() {
    check("[A6]");
}

#[test]
fn a7_limit_stops_sweep() {
    check("[A7]");
}

#[test]
fn a8_self_cross_after_fill() {
    check("[A8]");
}

#[test]
fn a9_eligibility_before_ownership() {
    check("[A9]");
}

#[test]
fn a10_zero_rejected() {
    check("[A10]");
}

#[test]
fn a11_large_queue() {
    check("[A11]");
}

#[test]
fn a12_malformed_lines() {
    check("[A12]");
}

#[test]
fn b1_cancel_owner_fifo_and_last_partial() {
    check("[B1]");
}

#[test]
fn b2_cancel_bid_head_tail_and_unknown() {
    check("[B2]");
}

#[test]
fn b3_invalid_and_expired_targets() {
    check("[B3]");
}

#[test]
fn c1_empty_and_sweep() {
    check("[C1]");
}

#[test]
fn c2_partial_budget() {
    check("[C2]");
}

#[test]
fn c3_insufficient_depth() {
    check("[C3]");
}

#[test]
fn c4_multi_level_affordability() {
    check("[C4]");
}

#[test]
fn c5_self_trade_precedence() {
    check("[C5]");
}

#[test]
fn c6_market_sell_self_cross() {
    check("[C6]");
}

#[test]
fn c7_budget_bounds() {
    check("[C7]");
}

#[test]
fn c8_exact_and_maximum() {
    check("[C8]");
}

#[test]
fn d1_reuse_level_after_partial_cancel() {
    check("[D1]");
}

#[test]
fn d2_budget_one_paise_below_maximum_trade() {
    check("[D2]");
}
