# 02 · Lamport Clocks

## Lab: causal event log

Simulate three nodes with skewed wall clocks exchanging messages.

### Build

- Stamp events with Lamport logical clocks.
- Add vector clocks to distinguish causal order from concurrency.
- Print wall-clock order and causal order side by side.

### Done when

A test shows wall-clock timestamps ordering events incorrectly while logical and vector clocks preserve the causal relationships.

**Build date:** 2 January 2027  
**Status:** Planned

## Run

```sh
cargo run -p lamport-clocks
```
