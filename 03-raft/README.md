# 03 · Raft

## Lab: replicated key-value store

Implement the smallest useful Raft cluster.

### Build

- Three nodes with follower, candidate, and leader states.
- Terms and randomised election timeouts.
- Leader log replication and majority commit.
- Apply committed commands to a key-value state machine.

### Done when

Killing the leader preserves committed writes, a new leader is elected, and an isolated minority node cannot commit new writes.

Membership changes and snapshots are stretch goals.

**Build date:** 9 January 2027  
**Status:** Planned

## Run

```sh
cargo run -p raft
```
