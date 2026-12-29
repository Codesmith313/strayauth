//! Invariants and watched numbers are the author's code. When it panics, the probe says which one it was,
//! and never passes for that reason.

mod common;

use soroban_sdk::{contract, contractimpl, token::TokenClient, Address, Env, IntoVal};
use strayauth::{Call, Probe, ProbeError, Report, Skip, Verdict};

/// Fails once tokens have moved without shares, which only a replay does.
fn unless_backed(env: &Env, s: &common::Vault) {
    assert!(common::backed(env, s), "the author did not expect this");
}

fn with_rule<'a>() -> Probe<'a, common::Vault> {
    common::deposit(common::loose, 100).invariant("a rule", |env, s| {
        unless_backed(env, s);
        true
    })
}

fn with_number<'a>() -> Probe<'a, common::Vault> {
    common::deposit(common::loose, 100).watch("a number", |env, s| {
        unless_backed(env, s);
        1
    })
}

fn panicked(name: &str) -> Verdict {
    Verdict::Skipped(Skip::Panicked(name.to_string()))
}

#[test]
fn a_panic_after_a_replay_is_not_checked_and_has_a_name() {
    for (probe, name) in [(with_rule(), "a rule"), (with_number(), "a number")] {
        let report = probe.run().unwrap();
        assert_eq!(report.findings.len(), 1);
        assert_eq!(report.findings[0].verdict, panicked(name));
        assert_eq!(report.skipped().count(), 1);
        let text = report.to_string();
        assert!(text.contains("SKIPPED"), "{text}");
        assert!(text.contains(&format!("`{name}` panicked")), "{text}");
        assert!(!text.contains("  ok  "), "{text}");
    }
}

/// Whether `check` panics with the report that names the closure.
fn fails(check: impl Fn(&Report)) {
    for (probe, name) in [(with_rule(), "a rule"), (with_number(), "a number")] {
        let report = probe.run().unwrap();
        let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(&report)));
        let message = *checked.unwrap_err().downcast::<String>().unwrap();
        assert!(message.contains(name), "{message}");
    }
}

#[test]
fn assert_no_stray_auth_fails() {
    fails(Report::assert_no_stray_auth);
}

/// Also when the function is allowed to be stray.
#[test]
fn assert_no_stray_auth_except_fails() {
    fails(|report| report.assert_no_stray_auth_except(&["transfer"]));
}

#[test]
fn assert_unbroken_fails() {
    fails(Report::assert_unbroken);
}

#[test]
fn a_panic_before_the_call_is_an_error_with_the_name() {
    let rule = common::deposit(common::loose, 100).invariant("a rule", |_, _| panic!("always"));
    let number = common::deposit(common::loose, 100).watch("a number", |_, _| panic!("always"));
    for (probe, name) in [(rule, "a rule"), (number, "a number")] {
        let error = probe.run().unwrap_err();
        assert_eq!(error, ProbeError::Panicked(name.to_string()));
        assert!(error.to_string().contains(name), "{error}");
    }
}

#[test]
fn a_panic_after_the_ordinary_call_is_an_error_with_the_name() {
    fn unless_empty(env: &Env, s: &common::Vault) {
        assert_eq!(common::balance(env, &s.token, &s.vault), 0);
    }
    let rule = common::deposit(common::loose, 100).invariant("a rule", |env, s| {
        unless_empty(env, s);
        true
    });
    let number = common::deposit(common::loose, 100).watch("a number", |env, s| {
        unless_empty(env, s);
        1
    });
    for (probe, name) in [(rule, "a rule"), (number, "a number")] {
        assert_eq!(
            probe.run(),
            Err(ProbeError::Panicked(name.to_string())),
            "{name}"
        );
    }
}

#[test]
fn a_panic_hides_an_invariant_that_broke_and_is_still_not_ok() {
    let report = with_rule().invariant("backed", common::backed).run();
    assert_eq!(report.unwrap().findings[0].verdict, panicked("a rule"));
}

/// Takes 1 and then 2 tokens, and checks the user for neither.
#[contract]
struct Till;

#[contractimpl]
impl Till {
    pub fn pay(env: Env, token: Address, user: Address) {
        let (token, till) = (
            TokenClient::new(&env, &token),
            env.current_contract_address(),
        );
        token.transfer(&user, &till, &1);
        token.transfer(&user, &till, &2);
    }
}

#[test]
fn another_stray_entry_keeps_its_own_result() {
    let probe = |panics: i128| {
        Probe::new(
            |env| {
                let vault = common::vault(env, common::loose);
                let till = env.register(Till, ());
                (vault, till)
            },
            |env, (s, till)| {
                Call::new(env, till, "pay", (&s.token, &s.user).into_val(env)).unwrap()
            },
        )
        .invariant("a rule", move |env, (s, till)| {
            assert_ne!(common::balance(env, &s.token, till), panics);
            true
        })
    };
    // Whichever of the two is replayed alone leaves 1 or 2 tokens. The whole call leaves 3.
    for (panics, expected) in [
        (1, [panicked("a rule"), Verdict::Detached]),
        (2, [Verdict::Detached, panicked("a rule")]),
    ] {
        let report = probe(panics).run().unwrap();
        let verdicts: Vec<_> = report.findings.iter().map(|f| f.verdict.clone()).collect();
        assert_eq!(verdicts, expected);
    }
}
