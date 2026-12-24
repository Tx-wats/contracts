/**
 * Typed error code map for the WatcherRegistry contract's `ContractError` enum.
 *
 * NOTE — contracts/watcher-registry/src/lib.rs's `ContractError` enum is
 * currently corrupted: `AdminNotFound` is declared twice (= 19 and = 17),
 * and discriminant value 18 is claimed by five different variant names
 * (`AdminAlreadyExists`, `BatchTooLarge`, `GuardianNotSet`,
 * `InvalidScopeTarget`, `LabelTooLong`); value 17 and 19 are also each
 * claimed by more than one variant. This is a pre-existing bug unrelated to
 * this change — the crate does not currently compile — and is out of scope
 * to fix here, since resolving it requires a human decision about which of
 * each colliding set of variants is the one that was actually meant to ship.
 *
 * Only discriminants 1-16, which are unambiguous, are included below.
 * Everything from 17 onward is deliberately omitted rather than guessed.
 */
export const WATCHER_ERROR_CODES = {
  1: "AlreadyInitialized",
  2: "Unauthorized",
  3: "NotInitialized",
  4: "LastAdmin",
  5: "WatcherNotFound",
  6: "NoPendingTransfer",
  7: "MaxWatchersReached",
  8: "MaxAdminsReached",
  9: "ActionAlreadyPending",
  10: "NoPendingAction",
  11: "TimelockNotExpired",
  12: "DelayTooLarge",
  13: "TimelockRequired",
  14: "Paused",
  15: "BelowMinWatchers",
  16: "AdminTransferExpired",
} as const;

export type WatcherErrorCode = keyof typeof WATCHER_ERROR_CODES;

/**
 * Decode a raw ContractError discriminant into its variant name.
 *
 * Returns `undefined` for codes 17 and above, which the contract's
 * `ContractError` enum currently assigns to more than one variant (see the
 * module doc comment above) — there is no single correct name to return.
 */
export function decodeError(code: number): string | undefined {
  return (WATCHER_ERROR_CODES as Record<number, string>)[code];
}
