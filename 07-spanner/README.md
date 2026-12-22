# 07 · Spanner

## Lab: TrueTime transaction simulator

Simulate Spanner's clock-uncertainty model across two shards.

### Build

- Represent time as an uncertainty interval rather than an exact instant.
- Assign commit timestamps to transactions.
- Enforce commit wait until uncertainty has passed.
- Demonstrate external consistency across shards.

### Done when

A transaction that starts after another transaction finishes always observes the earlier transaction's writes.

Finish with a comparison of Dynamo, Raft, and Spanner.

**Build date:** 6 February 2027  
**Status:** Planned

## Run

```sh
cargo run -p spanner
```
