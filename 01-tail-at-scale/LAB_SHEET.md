# Lab sheet · 01 · The Tail at Scale

**Paper:** *The Tail at Scale* — Jeffrey Dean and Luiz André Barroso  
**Status:** Main experiment set complete, including replica- and root-correlated slowness  
**Last updated:** 22 December 2026

## 1. Paper claim

Rare slow leaves become common root-request latency when fan-out is large. A system therefore needs tail-tolerant techniques, not only faster typical leaves.

The lab tests three responses to that problem:

- Wait for every leaf and preserve completeness.
- Return a good-enough partial result.
- Hedge slow leaves with backup requests while preserving completeness.
- Test whether hedging and partial results still help when slowness is correlated.

## 2. Smallest model

- **Actors:** One root request and 1, 10 or 100 leaf servers.
- **State per actor:** Each leaf has a sampled latency and a flag showing whether it entered a slow episode.
- **Messages or operations:** The root fans out to every leaf in parallel, then returns after all leaves, 95% of leaves or 50% of leaves respond. In the hedging experiment, a leaf that has not responded after 8 ms receives one backup request.
- **Assumptions:**
  - Normal leaf latency is uniform from roughly 2–6 ms.
  - The marginal slow-episode probability is 1%.
  - A slow episode adds an exponential delay with mean 70 ms.
  - Leaf latencies are completion times measured from the root request; they are not added sequentially.
  - Latency is truncated to whole milliseconds.
  - Baseline slowness is independent. Replica correlation makes a backup share its primary's slowness; root correlation clusters slowness within bad root requests at the same 1% marginal rate.
  - Only the occurrence of slowness is correlated, not its magnitude.
  - A hedged leaf completes at `min(primary_latency, 8 ms + backup_latency)`.
  - Hedging is applied only to `WaitForAll`, so its effect is not mixed with partial-result incompleteness.

## 3. Baseline behaviour

- **Input:** Fan-outs of 1, 10 and 100 leaves.
- **Operation:** Simulate 100,000 root requests for each configuration.
- **Primary seed:** 42.
- **Backup-request seed:** 1,000,003.
- **Root-state seed:** 7,000,001.
- **Expected output:** Root-request p95, p99 and p99.9 latency; percentage of roots containing at least one slow primary leaf; and extra load created by hedging.
- **Command to run it:**

```sh
cargo run -p tail-at-scale
cargo test -p tail-at-scale
```

## 4. Deliberate failure

- **Failure:** A leaf enters a slow episode.
- **When it happens:** Independently in the baseline; clustered by replica or root in the correlation experiments.
- **How often:** 1% marginal probability for primary leaves.
- **Delay:** Exponentially distributed with mean 70 ms, added to the normal 2–6 ms latency.
- **Independent or correlated:** Both are modelled. Replica correlation varies P(backup slow | primary slow). Root correlation concentrates slowness into a fraction `p_bad` of roots; in the sweep, leaves outside bad roots have zero slow probability, making it an extreme all-or-nothing model.

## 5. Prediction

Predictions recorded in the original lab guide:

1. At fan-out 100, most root requests will contain at least one slow leaf.
2. Returning at 95% will reduce p99 substantially, but at the cost of incomplete results.
3. Hedging at about p95 will create only a single-digit percentage of extra requests.
4. Hedging will help less under correlated slowness because the replica is likely to encounter the same bad conditions.

### Prediction check

1. **Confirmed:** 63.32% of fan-out-100 roots contained a slow leaf, close to the theoretical \(1 - 0.99^{100} \approx 63.40\%\).
2. **Confirmed:** At fan-out 100, returning at 95% reduced p99 from 328 ms to 5 ms, while discarding 5% of responses.
3. **Confirmed:** Hedging after 8 ms created 0.93% extra load at fan-out 100.
4. **Confirmed:** Replica correlation raised hedged p95 from 13 ms to 112 ms at the same 0.93% extra load. Root correlation raised hedged p99.9 from 83 ms to 223 ms as slowness concentrated into 2% of roots.

## 6. Metrics

For every configuration, the lab records:

- Root-request p95, p99 and p99.9 latency.
- Percentage of root requests containing at least one slow primary leaf.
- Completeness of the returned result.
- Extra requests created by hedging, as a percentage of primary leaf requests.

`p50` has not been added yet.

## 7. Experiments and results

| Fan-out | Strategy | Hedge policy | Completeness | p95 | p99 | p99.9 | Roots containing a slow leaf | Extra load |
| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | `WaitForAll` | None | 100% | 5 ms | 5 ms | 163 ms | 1.04% | 0.00% |
| 1 | `WaitForAll` | After 8 ms | 100% | 5 ms | 5 ms | 13 ms | 1.04% | 0.95% |
| 1 | `WaitForPartial(0.5)` | None | 100% after rounding | 5 ms | 5 ms | 163 ms | 1.04% | 0.00% |
| 1 | `ReturnAt95Percent` | None | 100% after rounding | 5 ms | 5 ms | 163 ms | 1.04% | 0.00% |
| 10 | `WaitForAll` | None | 100% | 50 ms | 165 ms | 330 ms | 9.53% | 0.00% |
| 10 | `WaitForAll` | After 8 ms | 100% | 11 ms | 13 ms | 13 ms | 9.53% | 0.93% |
| 10 | `WaitForPartial(0.5)` | None | 50% | 4 ms | 5 ms | 5 ms | 9.53% | 0.00% |
| 10 | `ReturnAt95Percent` | None | 100% after rounding | 50 ms | 165 ms | 330 ms | 9.53% | 0.00% |
| 100 | `WaitForAll` | None | 100% | 210 ms | 328 ms | 494 ms | 63.32% | 0.00% |
| 100 | `WaitForAll` | After 8 ms | 100% | 13 ms | 13 ms | 83 ms | 63.32% | 0.93% |
| 100 | `WaitForPartial(0.5)` | None | 50% | 4 ms | 4 ms | 4 ms | 63.32% | 0.00% |
| 100 | `ReturnAt95Percent` | None | 95% | 5 ms | 5 ms | 5 ms | 63.32% | 0.00% |

### Replica correlation sweep

Fan-out 100, `WaitForAll`, hedge after 8 ms.

| P(backup slow \| primary slow) | p95 | p99 | p99.9 | Extra load |
| ---: | ---: | ---: | ---: | ---: |
| 0.01 | 13 ms | 13 ms | 83 ms | 0.93% |
| 0.10 | 30 ms | 87 ms | 168 ms | 0.93% |
| 0.25 | 63 ms | 119 ms | 198 ms | 0.93% |
| 0.50 | 87 ms | 145 ms | 228 ms | 0.93% |
| 0.75 | 101 ms | 159 ms | 239 ms | 0.93% |
| 1.00 | 112 ms | 169 ms | 253 ms | 0.93% |

### Root correlation sweep

Fan-out 100, marginal slow rate fixed at 1%. Smaller `p_bad` means fewer bad roots, but a higher slow probability for every leaf inside them; leaves outside bad roots are never slow in this sweep.

| p_bad | Strategy | Hedge policy | p95 | p99 | p99.9 | Roots containing a slow leaf | Extra load |
| ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1.00 | `WaitForAll` | None | 210 ms | 328 ms | 494 ms | 63.32% | 0.00% |
| 1.00 | `WaitForAll` | After 8 ms | 13 ms | 13 ms | 83 ms | 63.32% | 0.93% |
| 1.00 | `ReturnAt95Percent` | None | 5 ms | 5 ms | 5 ms | 63.32% | 0.00% |
| 0.50 | `WaitForAll` | None | 209 ms | 323 ms | 494 ms | 43.48% | 0.00% |
| 0.50 | `WaitForAll` | After 8 ms | 13 ms | 30 ms | 108 ms | 43.48% | 0.93% |
| 0.50 | `ReturnAt95Percent` | None | 5 ms | 5 ms | 34 ms | 43.48% | 0.00% |
| 0.20 | `WaitForAll` | None | 204 ms | 324 ms | 481 ms | 19.93% | 0.00% |
| 0.20 | `WaitForAll` | After 8 ms | 13 ms | 61 ms | 144 ms | 19.93% | 0.93% |
| 0.20 | `ReturnAt95Percent` | None | 15 ms | 47 ms | 83 ms | 19.93% | 0.00% |
| 0.10 | `WaitForAll` | None | 190 ms | 320 ms | 479 ms | 9.96% | 0.00% |
| 0.10 | `WaitForAll` | After 8 ms | 19 ms | 85 ms | 169 ms | 9.96% | 0.92% |
| 0.10 | `ReturnAt95Percent` | None | 43 ms | 84 ms | 122 ms | 9.96% | 0.00% |
| 0.05 | `WaitForAll` | None | 5 ms | 318 ms | 483 ms | 4.96% | 0.00% |
| 0.05 | `WaitForAll` | After 8 ms | 5 ms | 108 ms | 190 ms | 4.96% | 0.93% |
| 0.05 | `ReturnAt95Percent` | None | 5 ms | 117 ms | 161 ms | 4.96% | 0.00% |
| 0.02 | `WaitForAll` | None | 5 ms | 299 ms | 481 ms | 1.99% | 0.00% |
| 0.02 | `WaitForAll` | After 8 ms | 5 ms | 133 ms | 223 ms | 1.99% | 0.93% |
| 0.02 | `ReturnAt95Percent` | None | 5 ms | 155 ms | 207 ms | 1.99% | 0.00% |

### Experiment summary

| Experiment | Change from baseline | Expected result | Actual result |
| --- | --- | --- | --- |
| Baseline fan-out | Increase fan-out from 1 to 10 to 100 | Slow roots become much more common | Slow-root rate rose from 1.04% to 9.53% to 63.32%; `WaitForAll` p95 rose from 5 ms to 50 ms to 210 ms |
| Partial result | Return after 95% of leaves | Large latency reduction with 5% incompleteness | At fan-out 100, p95 fell from 210 ms to 5 ms and p99.9 from 494 ms to 5 ms |
| Extreme partial result | Return after 50% of leaves | Slightly lower latency than returning at 95%, but much less complete | At fan-out 100, p95 was 4 ms instead of 5 ms, while completeness fell from 95% to 50% |
| Hedged requests | Send a backup after 8 ms while still waiting for all logical leaves | Large tail reduction for a small amount of extra load | At fan-out 100, p95 fell from 210 ms to 13 ms, p99.9 from 494 ms to 83 ms, with 0.93% extra load |
| Replica correlation | Raise P(backup slow \| primary slow) from 0.01 to 1.00 | Hedging should help less at the same extra load | Hedged p95 rose from 13 ms to 112 ms; extra load stayed at 0.93% |
| Root correlation | Concentrate the same 1% marginal slowness into fewer bad roots | Fewer roots affected, but affected roots much worse | Slow roots fell from 63.32% to 1.99%; hedged p99.9 rose from 83 ms to 223 ms; return-at-95% p99.9 rose from 5 ms to 207 ms |

## 8. Interpretation

### Fan-out amplifies rare slowness

Only 1% of leaves are slow, but at fan-out 100, 63.32% of root requests contain at least one slow leaf. Waiting for every leaf therefore makes the root request wait for a straggler in most cases, producing a p95 latency of 210 ms even though a normal leaf takes only about 2–6 ms.

### Returning at 95% is a strong completeness trade-off

At fan-out 100, returning after 95 leaves reduces p95 from 210 ms to 5 ms. The cost is explicit: 5% of the result is missing. This can be acceptable for search or recommendations, but not for exact balances, payments or inventory.

### Returning at 50% shows diminishing returns

`WaitForPartial` is a general strategy for any chosen fraction; it is fixed at 50% in the current run. At fan-out 100, dropping completeness from 95% to 50% improves p95 by only 1 ms, from 5 ms to 4 ms. The 95% strategy captures almost all of the latency benefit while retaining much more of the result.

### Hedging preserves completeness

Hedging after 8 ms keeps completeness at 100% and reduces fan-out-100 p95 from 210 ms to 13 ms. The cost is 0.93% extra requests. The p99.9 remains 83 ms because occasionally both the primary and backup are slow.

### Correlation weakens both mitigations

Replica correlation keeps hedging cost fixed at 0.93% extra load while hedged p95 rises from 13 ms to 112 ms as the backup becomes certain to share the primary's slowness. Hedging depends on replica independence.

Root correlation concentrates the same 1% marginal slowness into fewer roots. Most roots become completely clean, so unhedged p95 eventually improves to 5 ms, but bad roots become broadly slow. Hedged p99.9 rises from 83 ms to 223 ms and return-at-95% p99.9 rises from 5 ms to 207 ms. Partial results protect against a few stragglers, not a broadly bad period.

### Rounding matters at small fan-out

At fan-out 10, returning after 95% still waits for all 10 leaves because \(\lceil 0.95 \times 10 \rceil = 10\). It therefore matches `WaitForAll`. Partial-result strategies become meaningful only when the fan-out is large enough for the discarded fraction to contain whole leaves.

## 9. Two-hour plan and current progress

- **0–20 min:** Model and baseline path — done.
- **20–50 min:** First runnable fan-out experiment — done.
- **50–80 min:** Slow-episode injection and partial strategies — done.
- **80–100 min:** Hedged requests and extra-load measurement — done.
- **100–120 min:** Correlated slowness, tests, results tables and README notes — done.

## 10. Definition of done

- [x] One command runs the experiment.
- [x] The output shows baseline, partial-result, hedging and correlated-slowness behaviour.
- [x] Tests protect the central calculations and invariants.
- [x] The model, seeds and assumptions are recorded.
- [x] Limitations of the toy model are recorded.
- [x] The current result can be explained without referring to the code.
- [x] Replica- and root-correlated slowness are implemented and measured.
- [x] The current results are pushed and the lab README is updated.

## 11. Limitations

- Normal leaf latency is uniform and hard-capped at about 6 ms; real latency is more skewed.
- Latency is truncated to whole milliseconds, collapsing several percentiles to 4–5 ms.
- Only the occurrence of slowness is correlated, not its magnitude; a slow backup still draws an independent delay.
- Root correlation is an extreme all-or-nothing model with zero slow probability outside bad roots.
- Partial strategies measure latency saved but do not quantify the value or correctness cost of missing responses.
- The simulator does not model queueing feedback: extra hedged requests do not make other leaves slower.
- The model does not include cancellation cost, replica placement, network transfer time or root aggregation cost.

## 12. What I learned

- **What matched my prediction?** Rare leaf slowness became common at fan-out 100, returning at 95% removed most of the tail, hedging produced a large latency improvement for less than 1% extra load, and correlation weakened hedging.
- **What surprised me?** Returning after 50% was barely faster than returning after 95% — 4 ms versus 5 ms at p95 — despite discarding another 45% of the result. Root correlation also improved unhedged p95 while making the extreme tail worse for both mitigations.
- **What did the paper understand that my model omitted?** Real slowness can be correlated in magnitude as well as occurrence, and hedging can add load to an already stressed system, which this simulator does not model.
- **What would I steal for a real backend or database system?** Measure tail latency at the root-request level, hedge only after a delay near leaf p95, count the extra load explicitly, and use partial results only where the product can tolerate incompleteness.

## 13. Next step

The main lab is complete. Remaining work is documentation and optional refinement:

1. Update the Notion notes with the final results.
2. Use the results in the Sunday review and blog post.
3. Optionally report p50, sweep hedge delays, or switch latency to `f64`.
