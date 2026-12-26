//! Typed contract events for the alert registry.
//!
//! Each struct is declared with `#[contractevent]` so its shape is exported in
//! the contract spec. Topics and payload encodings are byte-for-byte identical
//! to the legacy `env.events().publish((symbol_short!(..), symbol_short!(..)), (..))`
//! calls they replaced: two static `Symbol` topics, and a data payload that is
//! either a tuple (`data_format = "vec"`) or a single value
//! (`data_format = "single-value"`). Field order is the payload order — do not
//! reorder fields.

use soroban_sdk::{contractevent, Address, BytesN, String, Symbol, Vec};

// ── admin.* ─────────────────────────────────────────────────────────────────

#[contractevent(topics = ["admin", "init"], data_format = "vec")]
pub struct AdminInit {
    pub admin: Address,
}

#[contractevent(topics = ["schema", "migrate"], data_format = "vec")]
pub struct SchemaMigrate {
    pub from: u32,
    pub to: u32,
}

#[contractevent(topics = ["admin", "guardian"], data_format = "vec")]
pub struct AdminGuardian {
    pub admin: Address,
    pub guardian: Option<Address>,
}

#[contractevent(topics = ["admin", "transfer"], data_format = "vec")]
pub struct AdminTransfer {
    pub old_admin: Address,
    pub new_admin: Address,
}

#[contractevent(topics = ["admin", "propose"], data_format = "vec")]
pub struct AdminPropose {
    pub admin: Address,
    pub new_admin: Address,
}

#[contractevent(topics = ["admin", "cancel"], data_format = "vec")]
pub struct AdminCancel {
    pub admin: Address,
}

#[contractevent(topics = ["admin", "upgrade"], data_format = "vec")]
pub struct AdminUpgrade {
    pub admin: Address,
    pub new_wasm_hash: BytesN<32>,
}

/// Payload is the bare caller address (not a tuple).
#[contractevent(topics = ["admin", "pause"], data_format = "single-value")]
pub struct AdminPause {
    pub caller: Address,
}

/// Tuple payload `(admin,)`.
#[contractevent(topics = ["admin", "unpause"], data_format = "vec")]
pub struct AdminUnpause {
    pub admin: Address,
}

/// Bare-address payload variant of `admin.unpause`, emitted when the
/// paused flag actually flips.
#[contractevent(topics = ["admin", "unpause"], data_format = "single-value")]
pub struct AdminUnpaused {
    pub admin: Address,
}

#[contractevent(topics = ["admin", "limit"], data_format = "vec")]
pub struct AdminLimit {
    pub admin: Address,
    /// One of `owner`, `contract`, `global`.
    pub scope: Symbol,
    pub limit: u32,
}

#[contractevent(topics = ["admin", "watchreg"], data_format = "vec")]
pub struct AdminWatchreg {
    pub admin: Address,
    pub watcher_registry: Option<Address>,
}

/// Per-owner limit override set (`Some`) or cleared (`None`) (#749).
#[contractevent(topics = ["admin", "ownerlim"], data_format = "vec")]
pub struct AdminOwnerLimit {
    pub admin: Address,
    pub owner: Address,
    pub limit: Option<u32>,
}

// ── alert.* ─────────────────────────────────────────────────────────────────

#[contractevent(topics = ["alert", "expiry"], data_format = "vec")]
pub struct AlertExpiry {
    pub config_id: u64,
    pub caller: Address,
    pub active_until_ledger: Option<u32>,
}

#[contractevent(topics = ["alert", "register"], data_format = "vec")]
pub struct AlertRegisterRedacted {
    pub version: u32,
    pub id: u64,
}

#[contractevent(topics = ["alert", "register"], data_format = "vec")]
pub struct AlertRegister {
    pub version: u32,
    pub id: u64,
    pub owner: Address,
    pub target_contract: Address,
    pub label: String,
    pub webhook_hash: BytesN<32>,
    pub rules: Vec<String>,
}

#[contractevent(topics = ["alert", "update"], data_format = "vec")]
pub struct AlertUpdate {
    pub config_id: u64,
    pub owner: Address,
    pub active: bool,
}

/// Gated deployments: the owner is omitted (#725).
#[contractevent(topics = ["alert", "update"], data_format = "vec")]
pub struct AlertUpdateRedacted {
    pub config_id: u64,
    pub active: bool,
}

#[contractevent(topics = ["alert", "act_set"], data_format = "vec")]
pub struct AlertActSet {
    pub config_id: u64,
    pub owner: Address,
    pub active: bool,
}

/// Gated deployments: the owner is omitted (#725).
#[contractevent(topics = ["alert", "act_set"], data_format = "vec")]
pub struct AlertActSetRedacted {
    pub config_id: u64,
    pub active: bool,
}

#[contractevent(topics = ["alert", "webhook"], data_format = "vec")]
pub struct AlertWebhook {
    pub version: u32,
    pub config_id: u64,
    pub caller: Address,
    pub webhook_hash: BytesN<32>,
}

/// Gated deployments: the webhook hash is omitted (#745).
#[contractevent(topics = ["alert", "webhook"], data_format = "vec")]
pub struct AlertWebhookRedacted {
    pub version: u32,
    pub config_id: u64,
    pub caller: Address,
}

#[contractevent(topics = ["alert", "wh_prop"], data_format = "vec")]
pub struct AlertWebhookPropose {
    pub version: u32,
    pub config_id: u64,
    pub caller: Address,
    pub webhook_hash: BytesN<32>,
}

/// Gated deployments: the webhook hash is omitted (#745).
#[contractevent(topics = ["alert", "wh_prop"], data_format = "vec")]
pub struct AlertWebhookProposeRedacted {
    pub version: u32,
    pub config_id: u64,
    pub caller: Address,
}

#[contractevent(topics = ["alert", "wh_conf"], data_format = "vec")]
pub struct AlertWebhookConfirm {
    pub version: u32,
    pub config_id: u64,
    pub caller: Address,
    pub webhook_hash: BytesN<32>,
}

/// Gated deployments: the webhook hash is omitted (#745).
#[contractevent(topics = ["alert", "wh_conf"], data_format = "vec")]
pub struct AlertWebhookConfirmRedacted {
    pub version: u32,
    pub config_id: u64,
    pub caller: Address,
}

#[contractevent(topics = ["alert", "wh_cancel"], data_format = "vec")]
pub struct AlertWebhookCancel {
    pub config_id: u64,
    pub caller: Address,
}

#[contractevent(topics = ["alert", "renew"], data_format = "vec")]
pub struct AlertRenew {
    pub config_id: u64,
    pub caller: Address,
}

#[contractevent(topics = ["alert", "label"], data_format = "vec")]
pub struct AlertLabel {
    pub config_id: u64,
    pub caller: Address,
}

#[contractevent(topics = ["alert", "remove"], data_format = "vec")]
pub struct AlertRemove {
    pub config_id: u64,
    pub caller: Address,
}

#[contractevent(topics = ["alert", "admin_off"], data_format = "vec")]
pub struct AlertAdminOff {
    pub config_id: u64,
    pub admin: Address,
    pub reason: u32,
}

#[contractevent(topics = ["alert", "admin_rm"], data_format = "vec")]
pub struct AlertAdminRemove {
    pub config_id: u64,
    pub admin: Address,
    pub reason: u32,
}

#[contractevent(topics = ["alert", "admin_on"], data_format = "vec")]
pub struct AlertAdminOn {
    pub config_id: u64,
    pub admin: Address,
}

#[contractevent(topics = ["alert", "xfer_prop"], data_format = "vec")]
pub struct AlertTransferPropose {
    pub config_id: u64,
    pub caller: Address,
    pub new_owner: Address,
    pub expires_at_ledger: u32,
}

#[contractevent(topics = ["alert", "transfer"], data_format = "vec")]
pub struct AlertTransfer {
    pub version: u32,
    pub config_id: u64,
    pub old_owner: Address,
    pub new_owner: Address,
    pub tags_cleared: u32,
    pub snooze_cleared: bool,
    pub expiry_cleared: bool,
    pub pending_webhook_cleared: bool,
}

/// Gated deployments: both owners are omitted (#725).
#[contractevent(topics = ["alert", "transfer"], data_format = "vec")]
pub struct AlertTransferRedacted {
    pub version: u32,
    pub config_id: u64,
    pub tags_cleared: u32,
    pub snooze_cleared: bool,
    pub expiry_cleared: bool,
    pub pending_webhook_cleared: bool,
}

#[contractevent(topics = ["alert", "xfer_rej"], data_format = "vec")]
pub struct AlertTransferReject {
    pub config_id: u64,
    pub new_owner: Address,
}

#[contractevent(topics = ["alert", "xfer_can"], data_format = "vec")]
pub struct AlertTransferCancel {
    pub config_id: u64,
    pub caller: Address,
}

/// A pending transfer was dropped without being accepted or rejected: either
/// overwritten by a new proposal or cleared by a retarget. Carries the
/// recipient that lost the offer so they are not left with no signal.
#[contractevent(topics = ["alert", "xfer_drop"], data_format = "vec")]
pub struct AlertTransferDrop {
    pub config_id: u64,
    pub caller: Address,
    pub previous_new_owner: Address,
}

#[contractevent(topics = ["alert", "rm_all"], data_format = "vec")]
pub struct AlertRemoveAll {
    pub caller: Address,
    pub count: u32,
}

#[contractevent(topics = ["alert", "bump"], data_format = "vec")]
pub struct AlertBump {
    pub config_id: u64,
    pub effective_ttl: u32,
}

#[contractevent(topics = ["alert", "tags"], data_format = "vec")]
pub struct AlertTags {
    pub version: u32,
    pub config_id: u64,
    pub caller: Address,
    pub tag_count: u32,
}

#[contractevent(topics = ["alert", "snooze"], data_format = "vec")]
pub struct AlertSnooze {
    pub version: u32,
    pub config_id: u64,
    pub caller: Address,
    pub until_ledger: u32,
}

#[contractevent(topics = ["alert", "bulk_off"], data_format = "vec")]
pub struct AlertBulkOff {
    pub caller: Address,
    pub count: u32,
}

#[contractevent(topics = ["alert", "retarget"], data_format = "vec")]
pub struct AlertRetarget {
    pub config_id: u64,
    pub old_target: Address,
    pub new_target: Address,
}

#[contractevent(topics = ["alert", "recount"], data_format = "vec")]
pub struct AlertRecount {
    pub owner: Address,
    pub actual_active: u32,
}

#[contractevent(topics = ["alert", "pruned"], data_format = "vec")]
pub struct AlertPruned {
    pub owner: Address,
    pub dropped: u32,
    pub dangling: Vec<u64>,
}

/// Gated deployments: the owner is replaced by the redacted version (#725).
#[contractevent(topics = ["alert", "pruned"], data_format = "vec")]
pub struct AlertPrunedRedacted {
    pub version: u32,
    pub dropped: u32,
    pub dangling: Vec<u64>,
}
