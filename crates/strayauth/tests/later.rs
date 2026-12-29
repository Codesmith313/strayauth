//! Whoever holds a stray entry also chooses when to submit it.

use soroban_sdk::{
    contract, contractclient, contractimpl,
    testutils::{Address as _, Ledger as _},
    Address, Env, IntoVal,
};
use strayauth::{Call, Probe, ProbeError, Verdict};

mod common;

/// Sells at a price that rises by one every ledger, until ledger 50.
#[contract]
struct Sale;

#[contractimpl]
impl Sale {
    pub fn buy(env: Env, user: Address) {
        user.require_auth();
        assert!(env.ledger().sequence() < 50, "sale over");
        env.storage()
            .instance()
            .set(&0_u32, &env.ledger().sequence());
    }

    pub fn paid(env: Env) -> u32 {
        env.storage().instance().get(&0_u32).unwrap_or(0)
    }

    pub fn time(env: Env) -> u64 {
        env.ledger().timestamp()
    }
}

#[contractclient(name = "BuyClient")]
#[allow(dead_code)] // Only the generated client is used.
trait Buy {
    fn buy(env: Env, user: Address);
}

/// Forwards to the sale without checking the user.
#[contract]
struct Broker;

#[contractimpl]
impl Broker {
    pub fn buy(env: Env, sale: Address, user: Address) {
        BuyClient::new(&env, &sale).buy(&user);
    }
}

fn purchase<'a>() -> Probe<'a, Address> {
    Probe::new(
        |env| env.register(Sale, ()),
        |env, sale| {
            let broker = env.register(Broker, ());
            Call::new(
                env,
                &broker,
                "buy",
                (sale, Address::generate(env)).into_val(env),
            )
            .unwrap()
        },
    )
    .watch("paid", |env, sale| {
        i128::from(SaleClient::new(env, sale).paid())
    })
    .watch("time", |env, sale| {
        i128::from(SaleClient::new(env, sale).time())
    })
}

#[test]
fn a_later_replay_sees_the_later_ledger() {
    let report = purchase().later(20).run().unwrap();
    assert_eq!(report.findings[0].verdict, Verdict::Detached);
    let [paid, time] = &report.findings[0].watched[..] else {
        panic!("two numbers expected")
    };
    assert_eq!(paid.detached - paid.intended, 20);
    assert_eq!(time.detached - time.intended, 100);
}

#[test]
fn a_replay_after_the_deadline_is_refused() {
    let report = purchase().later(60).run().unwrap();
    assert!(matches!(report.findings[0].verdict, Verdict::Refused(_)));
}

#[test]
fn without_a_delay_the_replay_happens_at_once() {
    let report = purchase().run().unwrap();
    let paid = &report.findings[0].watched[0];
    assert_eq!(paid.detached, paid.intended);
}

/// The ledger that the scenarios below start in, and the longest delay that still fits.
fn limit(start: u32) -> u32 {
    let mut info = Env::default().ledger().get();
    info.sequence_number = start;
    u32::MAX - info.max_live_until_ledger_checked().unwrap()
}

/// A loose deposit that starts in ledger `start`. The replay of its transfer writes entries.
fn deposit_from<'a>(start: u32) -> Probe<'a, common::Vault> {
    Probe::new(
        move |env| {
            env.ledger().set_sequence_number(start);
            common::vault(env, common::loose)
        },
        |env, s| Call::new(env, &s.vault, "deposit", (&s.user, 100_i128).into_val(env)).unwrap(),
    )
}

#[test]
fn a_delay_that_cannot_work_is_an_error_that_names_it() {
    for delay in [u32::MAX, u32::MAX - 1] {
        let error = purchase().later(delay).run().unwrap_err();
        assert_eq!(error, ProbeError::DelayTooLong(delay));
        assert!(error.to_string().contains(&delay.to_string()), "{error}");
    }
}

#[test]
fn the_longest_delay_that_fits_works_and_one_more_does_not() {
    for start in [0, 1_000, 3_000_000_000] {
        let longest = limit(start);
        let report = deposit_from(start).later(longest).run().unwrap();
        assert_eq!(report.findings[0].verdict, Verdict::Detached, "{start}");
        let error = deposit_from(start).later(longest + 1).run();
        assert_eq!(error, Err(ProbeError::DelayTooLong(longest + 1)));
    }
}

#[test]
fn ten_million_ledgers_are_fine() {
    let report = deposit_from(0).later(10_000_000).run().unwrap();
    assert_eq!(report.findings[0].verdict, Verdict::Detached);
}

/// Otherwise the same delay would fail as soon as the contract needs another signature.
#[test]
fn the_delay_is_checked_without_a_stray_entry() {
    let error = common::deposit(common::tied, 100).later(u32::MAX).run();
    assert_eq!(error, Err(ProbeError::DelayTooLong(u32::MAX)));
}
