use std::sync::LazyLock;

use opentelemetry::metrics::{Counter, Gauge, Histogram, Meter};
use opentelemetry::{KeyValue, global};

use crate::bridge::HypixelKey;

// The bucket boundaries that the OpenTelemetry conventions advise for HTTP durations.
pub(crate) const SECONDS: [f64; 14] = [
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];

// The global meter gives no-op instruments before Telemetry::init, so these start on first use.
pub(super) static HTTP_DURATION: LazyLock<Histogram<f64>> = LazyLock::new(|| {
    meter()
        .f64_histogram("http.client.request.duration")
        .with_description("Duration of requests to Discord, Hypixel, and Mojang")
        .with_unit("s")
        .with_boundaries(SECONDS.to_vec())
        .build()
});

static HYPIXEL_RATE_LIMIT: LazyLock<Gauge<u64>> = LazyLock::new(|| {
    meter()
        .u64_gauge("hybridge.hypixel.rate_limit.remaining")
        .with_description("Requests left for each Hypixel key until the limit resets")
        .build()
});

static FAILED_WRITES: LazyLock<Counter<u64>> = LazyLock::new(|| {
    meter()
        .u64_counter("hybridge.database.failed_writes")
        .with_description("Writes to the database that failed, so their change is not kept")
        .build()
});

static FAILED_BACKUPS: LazyLock<Counter<u64>> = LazyLock::new(|| {
    meter()
        .u64_counter("hybridge.database.failed_backups")
        .with_description("Scheduled backups of the database that failed")
        .build()
});

pub(crate) fn meter() -> Meter {
    global::meter("hybridge")
}

pub fn hypixel_rate_limit(key: HypixelKey, remaining: u32) {
    HYPIXEL_RATE_LIMIT.record(u64::from(remaining), &[KeyValue::new("key", key.name())]);
}

// The data that each write names is one of a few fixed phrases, so the metric has few series.
pub fn failed_write(what: &'static str) {
    FAILED_WRITES.add(1, &[KeyValue::new("what", what)]);
}

pub fn failed_backup() {
    FAILED_BACKUPS.add(1, &[]);
}
