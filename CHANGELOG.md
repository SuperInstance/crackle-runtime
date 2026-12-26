# Changelog

## 0.3.0

Fixed
- `transfer_entropy` returned 0 for every input (the terms had the wrong sign).
- `jsd`, `kl_divergence` and the kiln's shift reports binned each sample on its
  own range, so two samples far apart looked identical.
- `pearson_correlation` returned 0 for perfectly correlated values with a large offset.
- Phase transitions were skipped when the overall mean was 0, and their
  confidence was always 1.0.
- Correlation patterns could name tasks that did not supply the values.
- `mi_matrix` paired values from different tasks, and it and the other kiln
  tables came in a random order. They are now sorted by metric name.
- Panics on very large bin counts, window lengths, lags and uneven slices.

Changed
- Non-finite input gives NaN (functions) or is ignored (detectors).
- Phase transition confidence is `1 - sensitivity / shift`.
- Conservation patterns say "nearly constant". A metric that is always 0 counts.
- The documentation no longer says the kiln calls `CrackleTask::cool`.
