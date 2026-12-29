//! Without any invariant, the report still says what the whole call would have written.

mod common;

use soroban_sdk::{
    contract, contractimpl, map,
    testutils::{Address as _, Ledger as _},
    vec, Address, Env, IntoVal, Symbol, Vec,
};
use strayauth::{Call, Difference, Kind, Numbers, Probe};

#[test]
fn the_missing_shares_are_named_without_an_invariant() {
    let report = common::deposit(common::loose, 100).run().unwrap();
    let differences = &report.findings[0].differences;
    assert_eq!(differences.len(), 1, "{differences:?}");
    assert_eq!(differences[0].kind, Kind::Missing);
    let text = report.to_string();
    assert!(
        text.contains("never written: ") && text.contains(" Shares("),
        "{text}"
    );
}

#[test]
fn a_tied_call_has_no_differences() {
    let report = common::deposit(common::tied, 100).run().unwrap();
    assert!(report.findings[0].differences.is_empty());
}

/// Entries to write, with `None` for a deletion.
type Changes = Vec<(Symbol, Option<i128>)>;

/// Stores numbers under names. The one called `temporary` is stored that way.
#[contract]
struct Store;

#[contractimpl]
impl Store {
    pub fn signed(env: Env, user: Address, changes: Changes) {
        user.require_auth();
        Self::write(env, changes);
    }

    pub fn write(env: Env, changes: Changes) {
        for (name, number) in changes {
            let temporary = name == Symbol::new(&env, "temporary");
            let (short, long) = (env.storage().temporary(), env.storage().persistent());
            match number {
                Some(n) if temporary => short.set(&name, &n),
                Some(n) => long.set(&name, &n),
                None if temporary => short.remove(&name),
                None => long.remove(&name),
            }
        }
    }

    pub fn map(env: Env, name: Symbol) {
        env.storage()
            .persistent()
            .set(&name, &map![&env, (1_u32, 2_u32)]);
    }
}

/// Makes changes that the user signs for, then its own. Only the first ones can be replayed.
#[contract]
struct Outer;

#[contractimpl]
impl Outer {
    pub fn run(env: Env, store: Address, user: Address, signed: Changes, own: Changes) {
        let store = StoreClient::new(&env, &store);
        store.signed(&user, &signed);
        store.write(&own);
    }

    pub fn run_map(env: Env, store: Address, user: Address, name: Symbol) {
        let store = StoreClient::new(&env, &store);
        store.signed(&user, &vec![&env]);
        store.map(&name);
    }
}

struct Scenario {
    user: Address,
    store: Address,
    outer: Address,
}

fn scenario(env: &Env, name: &str, before: Option<i128>) -> Scenario {
    let store = env.register(Store, ());
    if before.is_some() {
        StoreClient::new(env, &store).write(&vec![env, (Symbol::new(env, name), before)]);
    }
    Scenario {
        user: Address::generate(env),
        store,
        outer: env.register(Outer, ()),
    }
}

type Change = Option<Option<i128>>;

/// One entry that holds `before`. The user signs for the change `signed`, and `own` comes after it.
fn probe<'a>(
    name: &'a str,
    before: Option<i128>,
    signed: Change,
    own: Change,
) -> Probe<'a, Scenario> {
    Probe::new(
        move |env| scenario(env, name, before),
        move |env, s| {
            let changes = |change: Change| -> Changes {
                let mut list = vec![env];
                if let Some(number) = change {
                    list.push_back((Symbol::new(env, name), number));
                }
                list
            };
            let args = (&s.store, &s.user, changes(signed), changes(own));
            Call::new(env, &s.outer, "run", args.into_val(env)).unwrap()
        },
    )
}

/// The only difference, and the report as text.
fn only(probe: &Probe<Scenario>) -> (Difference, String) {
    let report = probe.run().unwrap();
    assert_eq!(report.findings.len(), 1);
    let differences = &report.findings[0].differences;
    assert_eq!(differences.len(), 1, "{differences:?}");
    (differences[0].clone(), report.to_string())
}

fn numbers(before: Option<i128>, intended: Option<i128>, detached: Option<i128>) -> Numbers {
    let text = |n: Option<i128>| n.map(|n| n.to_string());
    Numbers {
        before: text(before),
        intended: text(intended),
        detached: text(detached),
    }
}

#[test]
fn numbers_are_right_at_all_three_moments() {
    let large = i128::MAX;
    for (before, signed, own, kind, intended, detached) in [
        // Only the whole call creates, changes or deletes the entry.
        (None, None, Some(Some(100)), Kind::Missing, Some(100), None),
        (
            Some(1),
            None,
            Some(Some(0)),
            Kind::Missing,
            Some(0),
            Some(1),
        ),
        (Some(9), None, Some(None), Kind::Missing, None, Some(9)),
        // The whole call undoes what the user signed for.
        (None, Some(Some(7)), Some(None), Kind::Extra, None, Some(7)),
        (
            Some(3),
            Some(Some(-7)),
            Some(Some(3)),
            Kind::Extra,
            Some(3),
            Some(-7),
        ),
        (
            Some(5),
            Some(None),
            Some(Some(5)),
            Kind::Extra,
            Some(5),
            None,
        ),
        // Both change it.
        (
            Some(1),
            Some(Some(10)),
            Some(Some(large)),
            Kind::Changed,
            Some(large),
            Some(10),
        ),
        (
            Some(1),
            Some(Some(10)),
            Some(None),
            Kind::Changed,
            None,
            Some(10),
        ),
        (
            Some(1),
            Some(None),
            Some(Some(2)),
            Kind::Changed,
            Some(2),
            None,
        ),
    ] {
        for name in ["lasting", "temporary"] {
            let (difference, text) = only(&probe(name, before, signed, own));
            assert_eq!(difference.kind, kind, "{text}");
            let expected = numbers(before, intended, detached);
            assert!(
                text.contains(&format!("\n               {expected}\n")),
                "{text}"
            );
            assert_eq!(difference.numbers, Some(expected));
        }
    }
}

#[test]
fn a_missing_entry_reads_as_none_and_not_as_zero() {
    assert_eq!(
        numbers(None, Some(0), None).to_string(),
        "none before, 0 as intended, none after the replay"
    );
}

/// Also when only one of the three values is a map.
#[test]
fn a_map_is_not_printed() {
    for before in [None, Some(5)] {
        let (difference, text) = only(&Probe::new(
            move |env| scenario(env, "entry", before),
            |env, s| {
                let args = (&s.store, &s.user, Symbol::new(env, "entry")).into_val(env);
                Call::new(env, &s.outer, "run_map", args).unwrap()
            },
        ));
        assert_eq!(difference.kind, Kind::Missing);
        assert_eq!(difference.numbers, None);
        assert!(!text.contains("as intended"), "{text}");
    }
}

/// The host keeps the old value of a temporary entry, but no contract can read it any more.
#[test]
fn a_temporary_entry_that_expired_before_the_call_is_none() {
    let (difference, _) = only(&Probe::new(
        |env| {
            let s = scenario(env, "temporary", Some(5));
            env.ledger()
                .with_mut(|ledger| ledger.sequence_number += 1_000);
            s
        },
        |env, s| {
            let own: Changes = vec![env, (Symbol::new(env, "temporary"), Some(6))];
            let args = (&s.store, &s.user, vec![env] as Changes, own).into_val(env);
            Call::new(env, &s.outer, "run", args).unwrap()
        },
    ));
    assert_eq!(difference.numbers, Some(numbers(None, Some(6), None)));
}

/// It may have expired by the time of the replay, so its old value could be wrong.
#[test]
fn a_delay_hides_numbers_of_temporary_entries_that_only_one_side_wrote() {
    let missing = |name| probe(name, Some(5), None, Some(Some(6))).later(1_000);
    let extra = |name| probe(name, Some(5), Some(Some(7)), Some(Some(5))).later(1_000);
    let changed = |name| probe(name, Some(5), Some(Some(7)), Some(Some(6))).later(1_000);
    assert_eq!(only(&missing("temporary")).0.numbers, None);
    assert_eq!(only(&extra("temporary")).0.numbers, None);
    let same =
        |before, intended, detached| Some(numbers(Some(before), Some(intended), Some(detached)));
    assert_eq!(only(&changed("temporary")).0.numbers, same(5, 6, 7));
    assert_eq!(only(&missing("lasting")).0.numbers, same(5, 6, 5));
    assert_eq!(only(&extra("lasting")).0.numbers, same(5, 5, 7));
}
