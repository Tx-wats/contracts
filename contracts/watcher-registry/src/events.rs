//! Typed contract events for the watcher registry.
//!
//! Each struct is declared with `#[contractevent]` so its shape is exported in
//! the contract spec. Topics and payload encodings are byte-for-byte identical
//! to the legacy `env.events().publish((symbol_short!(..), symbol_short!(..)), (..))`
//! calls they replaced: two static `Symbol` topics and a tuple payload
//! (`data_format = "vec"`). Field order is the payload order — do not reorder
//! fields.

use soroban_sdk::{contractevent, Address, BytesN, Vec};

use crate::AdminAction;

// ── admin.* ─────────────────────────────────────────────────────────────────

#[contractevent(topics = ["admin", "init"], data_format = "vec")]
pub struct AdminInit {
    pub admin: Address,
}

#[contractevent(topics = ["admin", "remove"], data_format = "vec")]
pub struct AdminRemove {
    pub caller: Address,
    pub target_admin: Address,
}

#[contractevent(topics = ["admin", "cancel"], data_format = "vec")]
pub struct AdminCancel {
    pub admin: Address,
}

/// Single-admin transfer proposal: `(admin, new_admin)`.
#[contractevent(topics = ["admin", "propose"], data_format = "vec")]
pub struct AdminPropose {
    pub admin: Address,
    pub new_admin: Address,
}

/// Timelocked action proposal: `(caller, ready_at)`.
#[contractevent(topics = ["admin", "propose"], data_format = "vec")]
pub struct AdminProposeAction {
    pub caller: Address,
    pub ready_at: u32,
}

#[contractevent(topics = ["admin", "queue"], data_format = "vec")]
pub struct AdminQueue {
    pub caller: Address,
    pub ready_at: u32,
    pub action: AdminAction,
}

#[contractevent(topics = ["admin", "pause"], data_format = "vec")]
pub struct AdminPause {
    pub caller: Address,
}

#[contractevent(topics = ["admin", "unpause"], data_format = "vec")]
pub struct AdminUnpause {
    pub caller: Address,
}

#[contractevent(topics = ["admin", "guardian"], data_format = "vec")]
pub struct AdminGuardian {
    pub admin: Address,
    pub guardian: Option<Address>,
}

#[contractevent(topics = ["admin", "upgrade"], data_format = "vec")]
pub struct AdminUpgrade {
    pub admin: Address,
    pub new_wasm_hash: BytesN<32>,
}

#[contractevent(topics = ["admin", "execute"], data_format = "vec")]
pub struct AdminExecute {
    pub caller: Address,
    pub proposer: Address,
    pub action: AdminAction,
}

#[contractevent(topics = ["admin", "req2sign"], data_format = "vec")]
pub struct AdminRequireDifferentExecutor {
    pub caller: Address,
    pub enable: bool,
}

#[contractevent(topics = ["admin", "timelock"], data_format = "vec")]
pub struct AdminTimelock {
    pub caller: Address,
    pub delay_ledgers: u32,
}

#[contractevent(topics = ["admin", "add"], data_format = "vec")]
pub struct AdminAdd {
    pub caller: Address,
    pub new_admin: Address,
}

#[contractevent(topics = ["admin", "transfer"], data_format = "vec")]
pub struct AdminTransfer {
    pub old_admins: Vec<Address>,
    pub new_admin: Address,
}

#[contractevent(topics = ["schema", "migrate"], data_format = "vec")]
pub struct SchemaMigrate {
    pub from: u32,
    pub to: u32,
}

// ── watcher.* ───────────────────────────────────────────────────────────────

#[contractevent(topics = ["watcher", "register"], data_format = "vec")]
pub struct WatcherRegister {
    pub watcher: Address,
}

#[contractevent(topics = ["watcher", "remove"], data_format = "vec")]
pub struct WatcherRemove {
    pub watcher: Address,
}

#[contractevent(topics = ["watcher", "replace"], data_format = "vec")]
pub struct WatcherReplace {
    pub old_watcher: Address,
    pub new_watcher: Address,
}

#[contractevent(topics = ["watcher", "scope"], data_format = "vec")]
pub struct WatcherScope {
    pub watcher: Address,
    pub scope: Vec<Address>,
}

#[contractevent(topics = ["watcher", "info"], data_format = "vec")]
pub struct WatcherInfoSet {
    pub watcher: Address,
    pub label: soroban_sdk::String,
    pub operator: soroban_sdk::String,
}

#[contractevent(topics = ["watcher", "unscoped"], data_format = "vec")]
pub struct WatcherUnscoped {
    pub watcher: Address,
}
