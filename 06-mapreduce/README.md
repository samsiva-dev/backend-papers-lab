# 06 · MapReduce

## Lab: fault-tolerant batch engine

Build a small MapReduce engine over log files or word counts.

### Build

- Map workers emitting key-value pairs.
- Shuffle and grouping by key.
- Reduce workers producing final output.
- Retry work when a worker fails mid-task.

### Done when

The final result is correct even after a worker is killed during execution.

Speculative execution for stragglers is a stretch goal.

**Build date:** 30 January 2027  
**Status:** Planned

## Run

```sh
cargo run -p mapreduce
```
