//! A saved ledger and the answers that a Stellar RPC server would give about it.
//!
//! `src/replay.rs` and `tests/replay.rs` both include this file, so it cannot use `crate::`.

use serde_json::{json, Value};
use soroban_sdk::{
    testutils::Address as _,
    token::StellarAssetClient,
    xdr::{LedgerKey, Limits, ReadXdr, WriteXdr},
    Address, Env, IntoVal,
};
use strayauth::{Call, LedgerSnapshot};

pub const VAULT: &[u8] = include_bytes!("../fixtures/vault_loose.wasm");

/// A ledger in which a user has 1,000 tokens, and two calls of that user.
pub struct Saved {
    pub ledger: LedgerSnapshot,
    /// Puts 100 tokens into the vault. The transfer inside can be submitted without it.
    pub deposit: Call,
    /// Sends 100 tokens to somebody. There is nothing smaller to submit.
    #[allow(dead_code)] // Only the tests of the built program use it.
    pub transfer: Call,
}

pub fn saved(user: fn(&Env) -> Address) -> Saved {
    let env = Env::default();
    env.mock_all_auths();
    let user = user(&env);
    let token = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    StellarAssetClient::new(&env, &token).mint(&user, &1_000);
    let vault = env.register(VAULT, (&token,));
    let friend = Address::generate(&env);
    let deposit = (&user, 100_i128).into_val(&env);
    let transfer = (&user, &friend, 100_i128).into_val(&env);
    Saved {
        deposit: Call::new(&env, &vault, "deposit", deposit).unwrap(),
        transfer: Call::new(&env, &token, "transfer", transfer).unwrap(),
        ledger: env.to_ledger_snapshot(),
    }
}

/// The `result` of a method that `strayauth replay` uses.
pub fn answer(ledger: &LedgerSnapshot, method: &str, params: &Value) -> Value {
    match method {
        "getLatestLedger" => json!({
            "protocolVersion": ledger.protocol_version,
            "sequence": ledger.sequence_number,
            "closeTime": "0"
        }),
        "getNetwork" => json!({ "passphrase": "a test network" }),
        "getLedgerEntries" => {
            let mut entries = Vec::new();
            // Like a server, leave out the keys that have no entry.
            for text in params["keys"].as_array().unwrap() {
                let key = LedgerKey::from_xdr_base64(text.as_str().unwrap(), Limits::none());
                let key = key.unwrap();
                let found = ledger.ledger_entries.iter().find(|(k, _)| **k == key);
                if let Some((_, (entry, live))) = found {
                    entries.push(json!({
                        "key": text,
                        "xdr": entry.data.to_xdr_base64(Limits::none()).unwrap(),
                        "lastModifiedLedgerSeq": entry.last_modified_ledger_seq,
                        "liveUntilLedgerSeq": live
                    }));
                }
            }
            json!({ "entries": entries })
        }
        other => panic!("unexpected method {other}"),
    }
}
