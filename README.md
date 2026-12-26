# crackle-runtime

**Detect emergent patterns across task outputs in Rust.** Fire tasks, cool the kiln, discover clustering, correlations, phase transitions, and conservation laws you didn't design.

[![crates.io](https://img.shields.io/crates/v/crackle-runtime.svg)](https://crates.io/crates/crackle-runtime)
[![docs.rs](https://docs.rs/crackle-runtime/badge.svg)](https://docs.rs/crackle-runtime)

```sh
cargo add crackle-runtime
```

## 30-Second Example

```rust
use crackle_runtime::{CrackleTask, Kiln, ThermalProfile, TaskOutput};

struct Sensor { reading: f64, id: String }

impl CrackleTask for Sensor {
    type Output = f64;
    fn fire(&self) -> TaskOutput<Self::Output> {
        TaskOutput::new(self.reading, vec![
            ("value".into(), self.reading),
            ("is_anomaly".into(), if self.reading > 40.0 { 1.0 } else { 0.0 }),
        ])
    }
    fn label(&self) -> String { self.id.clone() }
}

let mut kiln = Kiln::new(ThermalProfile::fast_cooling());
kiln.fire_and_record(Sensor { reading: 22.5, id: "s1".into() }).unwrap();
kiln.fire_and_record(Sensor { reading: 23.1, id: "s2".into() }).unwrap();
kiln.fire_and_record(Sensor { reading: 45.2, id: "s3".into() }).unwrap(); // outlier

let patterns = kiln.cool();
for p in &patterns {
    println!("[{}] {} (confidence: {:.2})", p.kind(), p.description(), p.confidence());
}
// [correlation] positive correlation between 'is_anomaly' and 'value' (r = 1.000) (confidence: 1.00)
// [phase transition] metric 'is_anomaly' shifted by 150.0% between first and second half of tasks (confidence: 0.80)
// [conservation law] metric 'value' is nearly constant across 3 tasks (sum: 90.800, std_dev: 10.562) (confidence: 0.65)
// [clustering] 2 tasks clustered together in metric space (avg distance: 0.600) (confidence: 0.60)
// [phase transition] metric 'value' shifted by 38.5% between first and second half of tasks (confidence: 0.22)
```

## What It Does

crackle-runtime runs tasks that produce **named metrics**, then analyzes all metrics together to find patterns that were invisible during individual execution:

| Pattern | What it detects |
|---------|----------------|
| **Clustering** | Tasks whose metrics are close in Euclidean space |
| **Phase Transition** | Metrics that shifted significantly between the first and second half of tasks |
| **Conservation** | Metrics that stay nearly constant (low coefficient of variation). It does not show that any law holds |
| **Correlation** | Pairs of metrics that move together (Pearson correlation) |

All detection runs after execution completes — no overhead during your hot path.

## Real-World Use Cases

- **CI/CD anomaly detection** — Feed build durations and test counts as tasks, detect when build times cluster oddly or shift unexpectedly
- **Load test analysis** — Run hundreds of request tasks, let the runtime find response-time clustering and throughput correlations
- **API response monitoring** — Track latency, status codes, payload sizes across endpoints; detect emerging patterns before they become incidents
- **Data pipeline quality** — Process records as tasks, detect conservation laws (row counts in = row counts out) and unexpected metric correlations

## API Reference

### `CrackleTask` — The Task Trait

Implement `fire()` to produce output with named metrics:

```text
pub trait CrackleTask {
    type Output;
    fn fire(&self) -> TaskOutput<Self::Output>;
    fn cool(&self, output: &TaskOutput<Self::Output>, all_metrics: &[(String, Vec<(String, f64)>)]) -> Vec<(String, f64)>;
    fn label(&self) -> String;
}
```

- `fire()` — Execute and return `TaskOutput` with your value and metrics
- `cool()` — Optional hook (default is no-op). The kiln does not call it
- `label()` — Human-readable task name for pattern reports

### `Kiln` — The Runtime

```rust
use crackle_runtime::{CrackleTask, Kiln, TaskOutput, ThermalProfile};

struct Double(f64);
impl CrackleTask for Double {
    type Output = f64;
    fn fire(&self) -> TaskOutput<f64> {
        TaskOutput::simple(self.0 * 2.0).with_metric("x", self.0)
    }
}

let mut kiln = Kiln::new(ThermalProfile::default());
kiln.fire_and_record(Double(1.0)).unwrap(); // Execute and store metrics
kiln.fire_all(vec![Double(2.0), Double(3.0)]).unwrap(); // Batch execute
for p in kiln.cool() {                      // Run pattern detection
    p.kind();           // Clustering | PhaseTransition | Conservation | Correlation
    p.description();    // Human-readable explanation
    p.confidence();     // 0.0–1.0, a score for ranking, not a probability
    p.involved_tasks(); // Which task labels are involved
    p.metrics();        // Additional detected metrics
}
kiln.reset();                               // Clear for next cycle
```

### `TaskOutput<T>`

```rust
use crackle_runtime::TaskOutput;

let output = TaskOutput::new(42.0, vec![("x".into(), 1.0)])
    .with_metric("y", 2.0);
```

### `ThermalProfile` — Sensitivity Control

| Profile | Behavior |
|---------|----------|
| `fast_cooling()` | Low thresholds, more patterns detected (good for exploration) |
| `default()` | Balanced |
| `slow_cooling()` | High thresholds, only strong patterns (good for production) |
| `no_detection()` | Skip detection entirely (benchmarking) |

```rust
use crackle_runtime::{CoolingRate, ThermalProfile};

let profile = ThermalProfile::default()
    .with_rate(CoolingRate::Fast)
    .without_clustering()      // disable specific detectors
    .without_correlations();
```

### `GlazeLayer` — Task Decorator

Enriches any task with derived metrics for better pattern detection:

```rust
use crackle_runtime::{CrackleTask, GlazeLayer, TaskOutput};

struct Reading(f64);
impl CrackleTask for Reading {
    type Output = f64;
    fn fire(&self) -> TaskOutput<f64> {
        TaskOutput::simple(self.0)
    }
}

let glazed = GlazeLayer::new(Reading(2.0))
    .with_derived_metric("magnitude", |out| out.value.abs())
    .with_derived_metric("log_value", |out| out.value.ln());
assert_eq!(glazed.fire().metrics.len(), 2);
```

## How It Works

1. **Fire phase** — Each task executes independently, producing a value and a set of named metrics
2. **Record** — The kiln stores all task outputs and their metrics
3. **Cool phase** — After all tasks complete, the runtime runs four detectors across the full metric set:
   - Clustering: pairwise Euclidean distance with configurable threshold
   - Phase transitions: difference of the first-half and second-half means, relative to the mean size of the values
   - Conservation: coefficient of variation below tolerance
   - Correlation: Pearson correlation between metric pairs
4. **Results** — Patterns sorted by confidence, with involved tasks and explanatory descriptions

No background threads. No async runtime. Pure synchronous detection that runs when you call `cool()`.

> **Note:** Despite the name "runtime", this crate is fully synchronous. There is no async executor, no background thread pool, and no event loop. The "runtime" refers to the firing/cooling lifecycle of the kiln, not an async runtime.

NaN and infinite metric values are ignored by the detectors. The functions in
`entropy`, `jsd`, `transfer_entropy` and so on return NaN for them, and for more
than 65536 bins. These are simple heuristics on whatever you feed them: a
reported pattern is a place to look, not a proof.

## Version history

See [CHANGELOG.md](CHANGELOG.md).

## Philosophy 🏺

The name comes from pottery: *crackle glaze* forms during cooling, not firing. The glaze and clay contract at different rates, producing fine cracks you can't design — only create conditions for. Similarly, the patterns crackle-runtime detects emerge from the aggregate behavior of your tasks, visible only in retrospect.

Inspired by ["The Potter Who Cracked the Glaze"](https://github.com/SuperInstance/ai-writings/tree/main/ford-creative-wheel) from the *Ford Creative Wheel* collection.

> *The firing was the transformation. The crack was the autobiography.*

## License

MIT
