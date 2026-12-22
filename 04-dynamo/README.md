# 04 · Dynamo

## Lab: eventually consistent cart store

Build a Dynamo-inspired shopping-cart store that remains writable during node failure.

### Build

- Consistent-hash ring.
- Three replicas per key.
- Configurable read and write quorums (`R` and `W`).
- Version siblings for concurrent updates.
- Cart merge logic for reconciliation.

### Done when

Two concurrent cart updates survive a node failure and reconcile without losing items.

**Build date:** 16 January 2027  
**Status:** Planned

## Run

```sh
cargo run -p dynamo
```
