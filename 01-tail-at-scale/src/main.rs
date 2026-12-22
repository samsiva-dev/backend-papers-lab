//! Fan-out latency experiment based on "The Tail at Scale"
//! by Jeffrey Dean and Luiz André Barroso.
//!
//! The simulation models one root request fanning out to many leaf
//! servers. Most leaves respond quickly, but a small fraction enter a
//! slow episode. The experiment compares waiting for every leaf,
//! returning after only part of the fan-out has responded, and hedging
//! slow leaves with backup requests while preserving completeness.
//!
//! This is a toy model: it demonstrates how rare leaf slowness becomes
//! common root-request latency at large fan-out, rather than reproducing
//! measurements from a production system.

use std::cmp::min;

// Fan-out widths to test. Comparing 1, 10 and 100 leaves shows how the
// probability of encountering at least one slow leaf grows with fan-out.
const LEAVES: [usize; 3] = [1, 10, 100];

// Number of simulated root requests for each configuration. A large
// sample keeps the p99.9 estimate reasonably stable.
const NUM_OF_REQUESTS: usize = 100_000;

// Percentiles reported across root requests. These are different from
// the fraction of leaves waited for inside one root request.
const PERCENTILE_95: f64 = 0.95;
const PERCENTILE_99: f64 = 0.99;
const PERCENTILE_999: f64 = 0.999;

/// A small deterministic pseudo-random number generator.
///
/// Using a fixed seed makes every experiment reproducible. This RNG is
/// adequate for a latency simulation, but it is not suitable for
/// cryptography or security-sensitive work.
struct Rng {
    /// Current xorshift state. It must never be zero.
    state: u64,
}

impl Rng {
    /// Creates an RNG from `seed`.
    ///
    /// Zero is replaced with a non-zero constant because xorshift would
    /// otherwise remain stuck at zero forever.
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed },
        }
    }

    /// Returns the next pseudo-random `u64` and advances the state.
    ///
    /// This is the xorshift64* algorithm: xor-shifts scramble the state,
    /// and the final multiplication improves the output bits.
    fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// Returns a pseudo-random value in the range `[0, 1)`.
    ///
    /// The top 53 bits are used because an `f64` has a 53-bit significand,
    /// allowing the integer to be represented exactly before scaling.
    fn next_f64(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / ((1_u64 << 53) as f64);
        ((self.next_u64() >> 11) as f64) * SCALE
    }

    /// Returns an exponentially distributed value with the given mean.
    ///
    /// Exponential delays are useful for slow episodes: most are moderate,
    /// but occasional values are much larger than the mean.
    fn next_exponential(&mut self, mean: f64) -> f64 {
        let u = self.next_f64();

        // Inverse-transform sampling for the exponential distribution.
        // `1.0 - u` is in `(0, 1]`, so the logarithm is always defined.
        -mean * (1.0 - u).ln()
    }
}

/// How many leaf responses the root waits for before returning.
#[derive(Debug, Clone, PartialEq)]
enum FanoutStrategy {
    /// Wait for every leaf. The root latency is the slowest leaf latency.
    WaitForAll,

    /// Return after the given fraction of leaves respond.
    ///
    /// The fraction is general: it can represent 35%, 45%, 50% or any
    /// other partial-result threshold. The current experiment fixes it
    /// at 50% as an extreme comparison point.
    WaitForPartial(f64),

    /// Return after 95% of leaves respond.
    ///
    /// This models a good-enough result: most data is present, while the
    /// slowest 5% of leaves are allowed to miss the response.
    ReturnAt95Percent,
}

/// Whether slow leaves receive a backup request.
#[derive(Debug, Clone, Copy)]
enum HedgePolicy {
    /// Send only the primary request for each leaf.
    None,

    /// Send a backup request if the primary has not finished within
    /// the given delay in milliseconds.
    ///
    /// The leaf completes when either the primary or the backup
    /// finishes first. Hedging spends extra requests to preserve
    /// completeness while reducing tail latency.
    AfterDelay(u64),
}

/// Probability that a primary leaf enters a slow episode when slowness is
/// independent. Root-correlated experiments keep this as the marginal
/// slow rate.
const BASE_SLOW_PROBABILITY: f64 = 0.01;

/// How slowness is correlated.
///
/// `ReplicaCorrelated` makes a backup share its primary's slowness, such
/// as a hot key or an expensive query that is slow on every replica.
/// `RootCorrelated` makes slowness cluster within a root request, such as
/// shared-resource contention or a generally overloaded period.
///
/// Limitation: only the *occurrence* of slowness is correlated. A slow
/// leaf still draws its own independent delay, so even a slow backup can
/// help by taking the smaller of two delays.
#[derive(Debug, Clone, Copy)]
enum SlownessCorrelation {
    /// The backup is slow with the base probability, regardless of the
    /// primary.
    Independent,

    /// If the primary is slow, the backup is slow with probability
    /// `backup_slow_probability_if_primary_slow`; otherwise it uses the
    /// base probability.
    ///
    /// `0.01` matches `Independent`, and `1.0` means the backup is always
    /// slow when the primary is slow.
    ReplicaCorrelated {
        backup_slow_probability_if_primary_slow: f64,
    },

    /// Each root is in a bad period with probability `p_bad`. In a bad
    /// period every leaf of that root, primary or backup, is slow with
    /// probability `p_slow_bad`. Outside a bad period, the probability is
    /// chosen so the overall marginal rate stays at the base probability,
    /// keeping comparisons with `Independent` fair.
    RootCorrelated { p_bad: f64, p_slow_bad: f64 },
}

impl SlownessCorrelation {
    /// Checks that every probability is valid and that the root-correlated
    /// model can preserve the base marginal slow rate.
    fn validate(&self) {
        match *self {
            SlownessCorrelation::Independent => {}
            SlownessCorrelation::ReplicaCorrelated {
                backup_slow_probability_if_primary_slow,
            } => {
                assert!(
                    (0.0..=1.0).contains(&backup_slow_probability_if_primary_slow),
                    "backup slow probability must be between 0 and 1"
                );
            }
            SlownessCorrelation::RootCorrelated { p_bad, p_slow_bad } => {
                assert!(
                    p_bad > 0.0 && p_bad <= 1.0,
                    "p_bad must be greater than 0 and at most 1"
                );
                assert!(
                    (0.0..=1.0).contains(&p_slow_bad),
                    "p_slow_bad must be between 0 and 1"
                );
                assert!(
                    p_bad * p_slow_bad <= BASE_SLOW_PROBABILITY,
                    "bad-period slowness alone exceeds the base marginal slow rate"
                );
            }
        }
    }

    /// Slow probability shared by all leaves of one root request.
    ///
    /// Only `RootCorrelated` draws from `root_rng`.
    fn root_slow_probability(&self, root_rng: &mut Rng) -> f64 {
        match *self {
            SlownessCorrelation::RootCorrelated { p_bad, p_slow_bad } => {
                if root_rng.next_f64() < p_bad {
                    p_slow_bad
                } else {
                    // Solve p_bad * p_slow_bad + (1 - p_bad) * p_good = base.
                    // Validation ensures the result is non-negative.
                    (BASE_SLOW_PROBABILITY - p_bad * p_slow_bad) / (1.0 - p_bad)
                }
            }
            _ => BASE_SLOW_PROBABILITY,
        }
    }
}

/// One simulated leaf-server response.
#[derive(Debug, Clone)]
struct Leaf {
    /// Leaf latency in whole milliseconds.
    ///
    /// The sampled floating-point latency is truncated, so sub-millisecond
    /// differences are intentionally ignored in this version.
    latency_ms: u64,

    /// Whether this leaf entered the injected slow episode.
    ///
    /// This records the cause directly instead of inferring slowness from
    /// an arbitrary latency threshold.
    is_slow: bool,
}

impl Leaf {
    /// Samples one leaf latency from the toy latency model.
    ///
    /// A normal leaf responds in roughly 2–6 ms. With the supplied
    /// probability, the leaf also receives an exponential slow-episode
    /// delay with mean 70 ms. The caller supplies the probability so
    /// replica- and root-correlated experiments can change it.
    fn new(rng: &mut Rng, slow_episode_probability: f64) -> Self {
        // Normal leaf latency, uniformly distributed over roughly 2–6 ms.
        let mut latency_ms = 2.0 + 4.0 * rng.next_f64();

        // Rare slow episode, modelling effects such as queueing, shared
        // resource contention, garbage collection or background work.
        let is_slow = rng.next_f64() < slow_episode_probability;
        if is_slow {
            latency_ms += rng.next_exponential(70.0);
        }

        Leaf {
            latency_ms: latency_ms as u64,
            is_slow,
        }
    }
}

/// The result of one simulated root request.
struct FanoutOutCome {
    /// Time until the root had enough leaf responses to return.
    latency_ms: u64,

    /// Number of slow primary leaves in the full fan-out.
    ///
    /// This counts slow primary leaves even if a partial strategy returned
    /// before waiting for them. It measures exposure to slowness, not
    /// necessarily slowness that delayed the returned response. Backup
    /// leaves are not counted here.
    slow_leaves: u64,

    /// Number of logical leaves for which a backup request was sent.
    hedged_leaves: u64,
}

/// Aggregate latency statistics for one experiment configuration.
struct Summary {
    /// 95th-percentile root latency.
    p95_latency_ms: u64,

    /// 99th-percentile root latency.
    p99_latency_ms: u64,

    /// 99.9th-percentile root latency.
    p999_latency_ms: u64,

    /// Fraction of roots containing at least one slow primary leaf.
    slow_root_rate: f64,

    /// Extra backup requests as a percentage of primary leaf requests.
    extra_load_pct: f64,
}

impl Summary {
    /// Builds percentile statistics from individual root outcomes.
    ///
    /// Percentiles use the nearest-rank method: after sorting root
    /// latencies, p95 is the value at rank `ceil(0.95 * n)`.
    fn from_outcomes(outcomes: &[FanoutOutCome], fanout_servers: usize) -> Self {
        // Extract and sort root latencies so percentile ranks can be
        // selected directly by index.
        let mut latencies: Vec<u64> = outcomes.iter().map(|o| o.latency_ms).collect();
        latencies.sort_unstable();

        // Convert percentile ranks to zero-based vector indices.
        let p95_index = (PERCENTILE_95 * latencies.len() as f64).ceil() as usize - 1;
        let p99_index = (PERCENTILE_99 * latencies.len() as f64).ceil() as usize - 1;
        let p999_index = (PERCENTILE_999 * latencies.len() as f64).ceil() as usize - 1;

        Summary {
            p95_latency_ms: latencies[p95_index],
            p99_latency_ms: latencies[p99_index],
            p999_latency_ms: latencies[p999_index],

            // A root is slow-exposed if any primary leaf entered a slow
            // episode.
            slow_root_rate: outcomes.iter().filter(|o| o.slow_leaves > 0).count() as f64
                / outcomes.len() as f64,

            // Extra load is measured against all primary leaf requests,
            // not root requests. For example, 0.93% means about 93 backup
            // requests for every 10,000 primary requests.
            extra_load_pct: outcomes
                .iter()
                .map(|o| o.hedged_leaves as f64)
                .sum::<f64>()
                / (outcomes.len() as f64 * fanout_servers as f64)
                * 100.0,
        }
    }
}

/// Simulates one root request fanning out to `fanout_to` leaves.
///
/// `wait_for` is the number of leaf responses required before the root
/// returns. It already encodes the selected strategy.
///
/// Primary, backup and root-state sampling use separate RNG streams.
/// This prevents backup or root-state sampling from shifting the sequence
/// of primary leaves and keeps runs comparable.
fn simulate_root(
    primary_rng: &mut Rng,
    backup_rng: &mut Rng,
    root_rng: &mut Rng,
    fanout_to: usize,
    wait_for: usize,
    hedge_policy: HedgePolicy,
    correlation: SlownessCorrelation,
) -> FanoutOutCome {
    let mut latencies = Vec::new();
    let mut slow_leaves = 0;
    let mut hedged_leaves = 0;

    // Slow probability for this root's leaves; backups inherit it unless
    // replica correlation overrides it for a slow primary.
    let root_slow_probability = correlation.root_slow_probability(root_rng);

    // Sample every leaf in the fan-out. Leaves are treated as parallel:
    // their latencies are completion times measured from the root request,
    // not delays added one after another.
    for _ in 0..fanout_to {
        let primary_leaf = Leaf::new(primary_rng, root_slow_probability);
        let delay: u64 = match hedge_policy {
            HedgePolicy::None => 0,
            HedgePolicy::AfterDelay(d) => d,
        };

        // A backup is sent only if the primary would still be running
        // when the hedge delay expires. Fast primaries create no extra
        // load.
        let backup_leaf = match hedge_policy {
            HedgePolicy::None => None,
            HedgePolicy::AfterDelay(d) => {
                if primary_leaf.latency_ms > d {
                    let backup_slow_probability = match correlation {
                        SlownessCorrelation::ReplicaCorrelated {
                            backup_slow_probability_if_primary_slow,
                        } if primary_leaf.is_slow => {
                            backup_slow_probability_if_primary_slow
                        }
                        _ => root_slow_probability,
                    };
                    Some(Leaf::new(backup_rng, backup_slow_probability))
                } else {
                    None
                }
            }
        };

        if let Some(backup) = backup_leaf {
            // The backup starts after `delay`, so its completion time is
            // `delay + backup.latency_ms`. The logical leaf finishes at
            // whichever request completes first.
            latencies.push(min(delay + backup.latency_ms, primary_leaf.latency_ms));
            hedged_leaves += 1;
        } else {
            latencies.push(primary_leaf.latency_ms);
        }

        // Slow-root exposure is based on primary leaves only. Counting
        // backups would mix the failure being measured with the
        // mitigation being tested.
        if primary_leaf.is_slow {
            slow_leaves += 1;
        }
    }

    // Sorting leaf completion times lets us select the moment when the
    // required number of responses has arrived. For example, with
    // fan-out 100 and `wait_for = 95`, index 94 is the 95th-fastest leaf.
    latencies.sort_unstable();
    let latency_ms = latencies[wait_for - 1];

    FanoutOutCome {
        latency_ms,
        slow_leaves,
        hedged_leaves,
    }
}

/// Runs one fan-out/strategy/hedge-policy configuration.
fn run_fanout_experiment(
    fanout_servers: usize,
    strategy: FanoutStrategy,
    hedge_policy: HedgePolicy,
    correlation: SlownessCorrelation,
) -> Summary {
    correlation.validate();
    // Resetting the seeds makes runs reproducible. For a fixed fan-out,
    // each strategy sees the same primary leaf samples. The backup stream
    // uses a different seed so backup samples are not correlated with the
    // primary sequence.
    let mut primary_rng = Rng::new(42);
    let mut backup_rng = Rng::new(1_000_003);
    let mut root_rng = Rng::new(7_000_001);
    let mut outcomes = Vec::new();

    for _ in 0..NUM_OF_REQUESTS {
        // Translate the strategy into a required response count.
        // `ceil` ensures the root waits for at least the requested
        // fraction; for example, 95% of 10 leaves rounds up to 10.
        let wait_for = match strategy {
            FanoutStrategy::WaitForAll => fanout_servers,
            FanoutStrategy::WaitForPartial(fraction) => {
                (fanout_servers as f64 * fraction).ceil() as usize
            }
            FanoutStrategy::ReturnAt95Percent => {
                (fanout_servers as f64 * 0.95).ceil() as usize
            }
        };

        outcomes.push(simulate_root(
            &mut primary_rng,
            &mut backup_rng,
            &mut root_rng,
            fanout_servers,
            wait_for,
            hedge_policy,
            correlation,
        ));
    }

    Summary::from_outcomes(&outcomes, fanout_servers)
}

/// Prints one experiment result in a consistent format.
///
/// Keeping the formatting in one helper prevents result rows from
/// drifting apart when new strategies or metrics are added. `label`
/// identifies sweep rows without requiring a separate print statement.
fn print_summary(
    label: Option<&str>,
    fanout_servers: usize,
    strategy: &FanoutStrategy,
    hedge_policy: HedgePolicy,
    summary: &Summary,
) {
    if let Some(label) = label {
        print!("{label}, ");
    }
    println!(
        "Fanout servers: {}, Strategy: {:?}, Hedge policy: {:?}, P95: {} ms, P99: {} ms, P999: {} ms, Slow root rate: {:.2}%, Extra load: {:.2}%",
        fanout_servers,
        strategy,
        hedge_policy,
        summary.p95_latency_ms,
        summary.p99_latency_ms,
        summary.p999_latency_ms,
        summary.slow_root_rate * 100.0,
        summary.extra_load_pct
    );
}

/// Prints one replica-correlation sweep row.
fn print_correlation_summary(
    fanout_servers: usize,
    backup_slow_probability_if_primary_slow: f64,
    summary: &Summary,
) {
    println!(
        "Fanout servers: {}, P(backup slow | primary slow): {:.2}, P95: {} ms, P99: {} ms, P999: {} ms, Extra load: {:.2}%",
        fanout_servers,
        backup_slow_probability_if_primary_slow,
        summary.p95_latency_ms,
        summary.p99_latency_ms,
        summary.p999_latency_ms,
        summary.extra_load_pct
    );
}

fn main() {
    // Run every fan-out width against the completion strategies.
    for &fanout_servers in &LEAVES {
        for strategy in [
            FanoutStrategy::WaitForAll,
            FanoutStrategy::WaitForPartial(0.5),
            FanoutStrategy::ReturnAt95Percent,
        ] {
            if strategy == FanoutStrategy::WaitForAll {
                // Hedging is tested only with `WaitForAll`. That isolates
                // extra load for lower latency at full completeness from
                // the partial-result trade-off of incomplete data.
                let summary_without_hedge = run_fanout_experiment(
                    fanout_servers,
                    strategy.clone(),
                    HedgePolicy::None,
                    SlownessCorrelation::Independent,
                );
                let summary_with_hedge = run_fanout_experiment(
                    fanout_servers,
                    strategy.clone(),
                    HedgePolicy::AfterDelay(8),
                    SlownessCorrelation::Independent,
                );

                print_summary(
                    None,
                    fanout_servers,
                    &strategy,
                    HedgePolicy::None,
                    &summary_without_hedge,
                );
                print_summary(
                    None,
                    fanout_servers,
                    &strategy,
                    HedgePolicy::AfterDelay(8),
                    &summary_with_hedge,
                );
            } else {
                // Partial strategies run without hedging so the cost of
                // incompleteness is visible on its own.
                let summary = run_fanout_experiment(
                    fanout_servers,
                    strategy.clone(),
                    HedgePolicy::None,
                    SlownessCorrelation::Independent,
                );
                print_summary(None, fanout_servers, &strategy, HedgePolicy::None, &summary);
            }
        }
    }

    // Sweep replica correlation at the widest fan-out. As the probability
    // rises, the backup is increasingly slow whenever the primary is, so
    // hedging keeps its extra load but loses its benefit.
    println!("\nReplica correlation sweep (WaitForAll, hedge after 8 ms):");
    for probability in [0.01, 0.1, 0.25, 0.5, 0.75, 1.0] {
        let summary = run_fanout_experiment(
            100,
            FanoutStrategy::WaitForAll,
            HedgePolicy::AfterDelay(8),
            SlownessCorrelation::ReplicaCorrelated {
                backup_slow_probability_if_primary_slow: probability,
            },
        );
        print_correlation_summary(100, probability, &summary);
    }

    // Sweep root-wide clustering at a fixed 1% marginal slow rate. This is
    // an extreme all-or-nothing model: setting p_slow_bad to base / p_bad
    // makes the slow probability outside bad roots exactly zero. A smaller
    // p_bad therefore concentrates the same slowness into fewer, worse
    // roots rather than creating more slowness overall.
    println!("\nRoot correlation sweep (fan-out 100, marginal slow rate 1%):");
    for p_bad in [1.0, 0.5, 0.2, 0.1, 0.05, 0.02] {
        let correlation = SlownessCorrelation::RootCorrelated {
            p_bad,
            p_slow_bad: BASE_SLOW_PROBABILITY / p_bad,
        };
        for (strategy, hedge_policy) in [
            (FanoutStrategy::WaitForAll, HedgePolicy::None),
            (FanoutStrategy::WaitForAll, HedgePolicy::AfterDelay(8)),
            (FanoutStrategy::ReturnAt95Percent, HedgePolicy::None),
        ] {
            let summary = run_fanout_experiment(100, strategy.clone(), hedge_policy, correlation);
            let label = format!("p_bad: {p_bad:.2}");
            print_summary(Some(&label), 100, &strategy, hedge_policy, &summary);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_is_reproducible_and_bounded() {
        let mut first = Rng::new(42);
        let mut second = Rng::new(42);

        for _ in 0..1_000 {
            let value = first.next_f64();
            assert_eq!(value, second.next_f64());
            assert!((0.0..1.0).contains(&value));
        }
    }

    #[test]
    fn summary_percentiles_and_extra_load_are_correct() {
        let outcomes: Vec<FanoutOutCome> = (1..=100)
            .map(|latency_ms| FanoutOutCome {
                latency_ms,
                slow_leaves: u64::from(latency_ms == 100),
                hedged_leaves: 1,
            })
            .collect();

        let summary = Summary::from_outcomes(&outcomes, 100);

        assert_eq!(summary.p95_latency_ms, 95);
        assert_eq!(summary.p99_latency_ms, 99);
        assert_eq!(summary.p999_latency_ms, 100);
        assert!((summary.slow_root_rate - 0.01).abs() < f64::EPSILON);
        // 100 backups / (100 roots * 100 primary leaves) = 1%.
        assert!((summary.extra_load_pct - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn partial_result_never_exceeds_wait_for_all() {
        let mut primary_rng = Rng::new(42);
        let mut backup_rng = Rng::new(1_000_003);
        let mut root_rng = Rng::new(7_000_001);
        let wait_for_all = simulate_root(
            &mut primary_rng,
            &mut backup_rng,
            &mut root_rng,
            100,
            100,
            HedgePolicy::None,
            SlownessCorrelation::Independent,
        );

        let mut primary_rng = Rng::new(42);
        let mut backup_rng = Rng::new(1_000_003);
        let mut root_rng = Rng::new(7_000_001);
        let partial = simulate_root(
            &mut primary_rng,
            &mut backup_rng,
            &mut root_rng,
            100,
            50,
            HedgePolicy::None,
            SlownessCorrelation::Independent,
        );

        assert!(partial.latency_ms <= wait_for_all.latency_ms);
        assert_eq!(partial.slow_leaves, wait_for_all.slow_leaves);
    }

    #[test]
    fn hedging_never_makes_root_slower() {
        let mut primary_rng = Rng::new(42);
        let mut backup_rng = Rng::new(1_000_003);
        let mut root_rng = Rng::new(7_000_001);
        let without_hedge = simulate_root(
            &mut primary_rng,
            &mut backup_rng,
            &mut root_rng,
            100,
            100,
            HedgePolicy::None,
            SlownessCorrelation::Independent,
        );

        let mut primary_rng = Rng::new(42);
        let mut backup_rng = Rng::new(1_000_003);
        let mut root_rng = Rng::new(7_000_001);
        let with_hedge = simulate_root(
            &mut primary_rng,
            &mut backup_rng,
            &mut root_rng,
            100,
            100,
            HedgePolicy::AfterDelay(8),
            SlownessCorrelation::Independent,
        );

        assert!(with_hedge.latency_ms <= without_hedge.latency_ms);
        assert_eq!(with_hedge.slow_leaves, without_hedge.slow_leaves);
    }

    #[test]
    fn root_correlation_preserves_marginal_rate() {
        // With p_bad = 0.02 and p_slow_bad = 0.5, bad roots contribute
        // 0.02 * 0.5 = 0.01, so good roots must have probability zero.
        let correlation = SlownessCorrelation::RootCorrelated {
            p_bad: 0.02,
            p_slow_bad: 0.5,
        };
        correlation.validate();

        let mut root_rng = Rng::new(7_000_001);
        let probabilities: Vec<f64> = (0..10_000)
            .map(|_| correlation.root_slow_probability(&mut root_rng))
            .collect();
        assert!(probabilities.iter().all(|p| *p == 0.0 || *p == 0.5));
        let average = probabilities.iter().sum::<f64>() / probabilities.len() as f64;
        assert!((average - BASE_SLOW_PROBABILITY).abs() < 0.002);
    }

    #[test]
    #[should_panic(expected = "p_slow_bad must be between 0 and 1")]
    fn invalid_root_correlation_is_rejected() {
        SlownessCorrelation::RootCorrelated {
            p_bad: 0.001,
            p_slow_bad: BASE_SLOW_PROBABILITY / 0.001,
        }
        .validate();
    }

    #[test]
    #[should_panic(expected = "backup slow probability must be between 0 and 1")]
    fn invalid_replica_correlation_is_rejected() {
        SlownessCorrelation::ReplicaCorrelated {
            backup_slow_probability_if_primary_slow: 1.5,
        }
        .validate();
    }
}
