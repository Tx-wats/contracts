/**
 * Typed error code map for the AlertRegistry contract's `ContractError` enum.
 *
 * NOTE — contracts/alert-registry/src/lib.rs's `ContractError` enum is
 * currently corrupted: several variant names are declared twice with
 * different discriminant values (`AdminTransferExpired` = 27 and = 34,
 * `NotAGuardian` = 24 and = 35, `TooManyTags` = 28 and = 36), and several
 * discriminant values are claimed by more than one variant (24, 25, 26, 34).
 * This is a pre-existing bug unrelated to this change — the crate does not
 * currently compile — and is out of scope to fix here, since resolving it
 * requires a human decision about which of each colliding pair is the
 * variant that was actually meant to ship.
 *
 * Only the discriminants below 24, plus the handful above it that are
 * unambiguous (29-33), are included below. Every colliding code (24, 25,
 * 26, 27, 28, 34, 35, 36) is deliberately omitted rather than guessed.
 * `scripts/check_doc_comments.py` / `contracts/alert-registry/src/error_codes.rs`
 * pin these same discriminants (and repeat the identical collisions) — see
 * that file for the enum as currently written.
 */
export const ALERT_ERROR_CODES = {
  1: "Unauthorized",
  2: "AlertNotFound",
  3: "AlreadyInitialized",
  4: "NotInitialized",
  5: "NotAWatcher",
  6: "InvalidWebhookHash",
  7: "LabelTooLong",
  8: "TooManyRules",
  9: "InvalidRuleDescriptor",
  10: "OwnerAlertLimitExceeded",
  11: "DuplicateAlertId",
  12: "NoPendingWebhook",
  13: "GlobalAlertLimitExceeded",
  14: "ContractAlertLimitExceeded",
  15: "DuplicateRule",
  16: "NoPendingTransfer",
  17: "InvalidWatcherRegistry",
  18: "Paused",
  19: "TransferExpired",
  20: "InvalidTransferRecipient",
  21: "AlertSuspended",
  22: "EmptyLabel",
  23: "NoopWebhookRotation",
  29: "WebhookProposalExpired",
  30: "RevisionMismatch",
  31: "InvalidTag",
  32: "SchemaVersionMismatch",
  33: "InvalidSchemaVersion",
} as const;

export type AlertErrorCode = keyof typeof ALERT_ERROR_CODES;

/**
 * Decode a raw ContractError discriminant into its variant name.
 *
 * Returns `undefined` for codes 24-28 and 34-36, which the contract's
 * `ContractError` enum currently assigns to more than one variant (see the
 * module doc comment above) — there is no single correct name to return.
 */
export function decodeError(code: number): string | undefined {
  return (ALERT_ERROR_CODES as Record<number, string>)[code];
}
