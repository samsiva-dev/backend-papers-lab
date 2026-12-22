# 05 · The Google File System

## Lab: mini chunk store

Build a metadata master and three chunkservers.

### Build

- Split files into chunks.
- Replicate every chunk across chunkservers.
- Support create, append, and read.
- Detect a missing chunkserver and re-replicate its chunks.

### Done when

A file remains readable after one chunkserver is removed, and the system restores the target replication factor.

**Build date:** 23 January 2027  
**Status:** Planned

## Run

```sh
cargo run -p google-file-system
```
