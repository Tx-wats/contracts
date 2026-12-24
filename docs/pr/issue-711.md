# Replace unsupported `String::chars()` in `set_alert_tags` (#711)

## Summary
`set_alert_tags` validated characters with `tag.chars()`, but
`soroban_sdk::String` is a host object without a `chars()` iterator, so the
contract could not build. Tags are now copied into a fixed `[u8; MAX_TAG_LEN]`
buffer with `copy_into_slice` and validated byte-by-byte.

## Changes
- `contracts/alert-registry/src/lib.rs`: replaced the `chars()` loop with a
  fixed buffer copy and a printable-ASCII check (`0x20..=0x7e`), which rejects
  control bytes, DEL and non-ASCII input.
- `contracts/alert-registry/src/tests.rs`: test covering a control byte, DEL
  and a non-ASCII tag, plus an accepted printable ASCII tag.

## Acceptance criteria
- [x] Each tag is copied into a fixed `[u8; MAX_TAG_LEN]` buffer via `copy_into_slice`.
- [x] Every byte must be printable ASCII; control/DEL/non-ASCII are rejected.
- [x] Tests cover control bytes, DEL and non-ASCII input.

## Validation
`cargo test -p alert-registry` — run locally where the toolchain/cache allowed;
results reported in the final summary.

closes #711
