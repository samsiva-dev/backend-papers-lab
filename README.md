# Backend Papers Lab

Seven distributed-systems papers, read and rebuilt as small labs.

The goal is not to recreate production systems. Each lab isolates one idea, implements the smallest version that demonstrates it, and then deliberately breaks it to expose the trade-off.

## Papers and labs

| Week | Paper | Lab | Status |
|---|---|---|---|
| 1 | [The Tail at Scale](01-tail-at-scale/) | Fan-out latency lab | Complete |
| 2 | [Time, Clocks, and the Ordering of Events](02-lamport-clocks/) | Causal event log | Planned |
| 3 | [Raft](03-raft/) | Replicated key-value store | Planned |
| 4 | [Dynamo](04-dynamo/) | Eventually consistent cart store | Planned |
| 5 | [The Google File System](05-google-file-system/) | Mini chunk store | Planned |
| 6 | [MapReduce](06-mapreduce/) | Fault-tolerant batch engine | Planned |
| 7 | [Spanner](07-spanner/) | TrueTime transaction simulator | Planned |

## Implementation

All seven labs are implemented in **Rust** as one Cargo workspace. Each lab is an independent crate so it can be built, tested, and broken without depending on the others.

```sh
cargo test --workspace
cargo run -p tail-at-scale
```

## Weekly rhythm

- **Monday:** first pass through the paper
- **Wednesday:** deep read
- **Saturday:** two-hour build
- **Sunday:** review and explain the idea in my own words

## Questions for every lab

1. What failure or variability does this design tolerate?
2. What guarantee remains when something breaks?
3. What does the design sacrifice: consistency, availability, latency, simplicity, or cost?
4. Which assumption would fail first in a real production system?
