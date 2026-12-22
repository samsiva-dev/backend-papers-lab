# 01 · The Tail at Scale

## Lab: fan-out latency simulator

A deterministic Rust simulation of how rare slow leaves become common root-request latency under fan-out.

## Model

- Fan-out: 1, 10 and 100 leaves
- Root requests per configuration: 100,000
- Primary seed: 42
- Backup-request seed: 1,000,003
- Root-state seed: 7,000,001
- Normal leaf latency: uniform from roughly 2–6 ms
- Slow episode: 1% marginal probability; a slow leaf adds an exponential delay with mean 70 ms
- Correlation models:
  - `Independent`: primary and backup slowness are independent
  - `ReplicaCorrelated`: if the primary is slow, the backup is slow with a chosen conditional probability
  - `RootCorrelated`: slowness clusters in bad root requests while the marginal slow rate stays at 1%
- Strategies:
  - `WaitForAll`: wait for every leaf
  - `WaitForPartial(fraction)`: return after the given fraction of leaves respond; fixed at 50% in the current run
  - `ReturnAt95Percent`: return after 95% of leaves respond
- Hedging: tested only with `WaitForAll`; if a primary leaf has not finished after 8 ms, send one backup and use whichever finishes first
- Reported latency: p95, p99 and p99.9 across root requests
- Slow root rate: percentage of root requests containing at least one slow primary leaf
- Extra load: backup requests as a percentage of primary leaf requests

## Run

```sh
cargo run -p tail-at-scale
cargo test -p tail-at-scale
```

## Results

| Fan-out | Strategy | Hedge policy | Completeness | p95 | p99 | p99.9 | Roots containing a slow leaf | Extra load |
| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | WaitForAll | None | 100% | 5 ms | 5 ms | 163 ms | 1.04% | 0.00% |
| 1 | WaitForAll | After 8 ms | 100% | 5 ms | 5 ms | 13 ms | 1.04% | 0.95% |
| 1 | WaitForPartial(0.5) | None | 100% after rounding | 5 ms | 5 ms | 163 ms | 1.04% | 0.00% |
| 1 | ReturnAt95Percent | None | 100% after rounding | 5 ms | 5 ms | 163 ms | 1.04% | 0.00% |
| 10 | WaitForAll | None | 100% | 50 ms | 165 ms | 330 ms | 9.53% | 0.00% |
| 10 | WaitForAll | After 8 ms | 100% | 11 ms | 13 ms | 13 ms | 9.53% | 0.93% |
| 10 | WaitForPartial(0.5) | None | 50% | 4 ms | 5 ms | 5 ms | 9.53% | 0.00% |
| 10 | ReturnAt95Percent | None | 100% after rounding | 50 ms | 165 ms | 330 ms | 9.53% | 0.00% |
| 100 | WaitForAll | None | 100% | 210 ms | 328 ms | 494 ms | 63.32% | 0.00% |
| 100 | WaitForAll | After 8 ms | 100% | 13 ms | 13 ms | 83 ms | 63.32% | 0.93% |
| 100 | WaitForPartial(0.5) | None | 50% | 4 ms | 4 ms | 4 ms | 63.32% | 0.00% |
| 100 | ReturnAt95Percent | None | 95% | 5 ms | 5 ms | 5 ms | 63.32% | 0.00% |


### Replica correlation sweep

Fan-out 100, `WaitForAll`, hedge after 8 ms. Extra load stays constant because hedging is triggered by primary latency; only the backup's chance of sharing the primary's slowness changes.

| P(backup slow \| primary slow) | p95 | p99 | p99.9 | Extra load |
| ---: | ---: | ---: | ---: | ---: |
| 0.01 | 13 ms | 13 ms | 83 ms | 0.93% |
| 0.10 | 30 ms | 87 ms | 168 ms | 0.93% |
| 0.25 | 63 ms | 119 ms | 198 ms | 0.93% |
| 0.50 | 87 ms | 145 ms | 228 ms | 0.93% |
| 0.75 | 101 ms | 159 ms | 239 ms | 0.93% |
| 1.00 | 112 ms | 169 ms | 253 ms | 0.93% |

### Root correlation sweep

Fan-out 100 with the marginal slow rate fixed at 1%. This is an extreme all-or-nothing model: a fraction `p_bad` of roots are bad, each leaf in a bad root is slow with probability `0.01 / p_bad`, and leaves outside bad roots are never slow. Smaller `p_bad` concentrates the same slowness into fewer, worse roots.

| p_bad | Strategy | Hedge policy | p95 | p99 | p99.9 | Roots containing a slow leaf | Extra load |
| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1.00 | WaitForAll | None | 210 ms | 328 ms | 494 ms | 63.32% | 0.00% |
| 1.00 | WaitForAll | After 8 ms | 13 ms | 13 ms | 83 ms | 63.32% | 0.93% |
| 1.00 | ReturnAt95Percent | None | 5 ms | 5 ms | 5 ms | 63.32% | 0.00% |
| 0.50 | WaitForAll | None | 209 ms | 323 ms | 494 ms | 43.48% | 0.00% |
| 0.50 | WaitForAll | After 8 ms | 13 ms | 30 ms | 108 ms | 43.48% | 0.93% |
| 0.50 | ReturnAt95Percent | None | 5 ms | 5 ms | 34 ms | 43.48% | 0.00% |
| 0.20 | WaitForAll | None | 204 ms | 324 ms | 481 ms | 19.93% | 0.00% |
| 0.20 | WaitForAll | After 8 ms | 13 ms | 61 ms | 144 ms | 19.93% | 0.93% |
| 0.20 | ReturnAt95Percent | None | 15 ms | 47 ms | 83 ms | 19.93% | 0.00% |
| 0.10 | WaitForAll | None | 190 ms | 320 ms | 479 ms | 9.96% | 0.00% |
| 0.10 | WaitForAll | After 8 ms | 19 ms | 85 ms | 169 ms | 9.96% | 0.92% |
| 0.10 | ReturnAt95Percent | None | 43 ms | 84 ms | 122 ms | 9.96% | 0.00% |
| 0.05 | WaitForAll | None | 5 ms | 318 ms | 483 ms | 4.96% | 0.00% |
| 0.05 | WaitForAll | After 8 ms | 5 ms | 108 ms | 190 ms | 4.96% | 0.93% |
| 0.05 | ReturnAt95Percent | None | 5 ms | 117 ms | 161 ms | 4.96% | 0.00% |
| 0.02 | WaitForAll | None | 5 ms | 299 ms | 481 ms | 1.99% | 0.00% |
| 0.02 | WaitForAll | After 8 ms | 5 ms | 133 ms | 223 ms | 1.99% | 0.93% |
| 0.02 | ReturnAt95Percent | None | 5 ms | 155 ms | 207 ms | 1.99% | 0.00% |

## Interpretation

At fan-out 100, 63.32% of root requests contain at least one slow leaf, close to the theoretical \(1 - 0.99^{100} \approx 63.40\%\). Waiting for every leaf exposes the root request to the slowest leaf, producing a p95 latency of 210 ms. Returning after 95% of leaves respond avoids most slow episodes and reduces p95 latency to 5 ms, at the cost of returning an incomplete result.

At fan-out 10, `ReturnAt95Percent` still waits for all 10 leaves because \(\lceil 0.95 \times 10 \rceil = 10\), so it matches `WaitForAll`.

Hedging preserves completeness: at fan-out 100, sending a backup after 8 ms reduces p95 from 210 ms to 13 ms and p99.9 from 494 ms to 83 ms, at a cost of 0.93% extra requests. The remaining tail occurs when both the primary and backup are slow.

`WaitForPartial` is a general partial-result strategy for any chosen fraction. At the current 50% setting and fan-out 100, it improves p95 by only 1 ms over returning at 95% — 4 ms versus 5 ms — while discarding another 45% of the result.

Replica correlation weakens hedging without changing its cost: as P(backup slow | primary slow) rises from 0.01 to 1.00, hedged p95 rises from 13 ms to 112 ms while extra load stays at 0.93%. Hedging depends on replica independence.

Root correlation redistributes slowness rather than increasing it. As `p_bad` falls from 1.00 to 0.02, roots containing a slow leaf fall from 63.32% to 1.99% and unhedged p95 improves from 210 ms to 5 ms, because most roots are completely clean. But bad roots become much worse: hedged p99.9 rises from 83 ms to 223 ms and return-at-95% p99.9 rises from 5 ms to 207 ms. Partial results protect against a few stragglers, not a broadly bad period.

## Limitations

- Normal leaf latency is uniform and hard-capped at about 6 ms; real latency is more skewed.
- Latency is truncated to whole milliseconds.
- Only the occurrence of slowness is correlated, not its magnitude: a slow backup still draws an independent delay, so hedging retains some benefit even when the backup is always slow.
- Root correlation is an extreme all-or-nothing model with zero slow probability outside bad roots.
- Partial strategies report latency saved but do not quantify the value of the missing responses.
- Hedged requests do not add queueing pressure to other leaves in this simulator.

## Tests

`cargo test -p tail-at-scale` covers RNG reproducibility, percentile and extra-load calculations, partial results never exceeding wait-for-all, hedging never making a root slower, root-correlation marginal-rate preservation, and rejection of invalid probabilities.

## Next

- Optional: report p50 as well as p95, p99 and p99.9.
- Optional: sweep hedge delays and use floating-point latency.

**Status:** Main experiment set complete: fan-out, partial results, hedged requests, replica correlation and root correlation.
