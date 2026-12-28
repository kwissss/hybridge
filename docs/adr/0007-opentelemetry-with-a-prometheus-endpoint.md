# OpenTelemetry with a Prometheus endpoint

Hybridge records its metrics once, with the OpenTelemetry API. One meter provider gives them to two readers: a Prometheus exporter behind `/metrics`, which does not depend on OTLP, and an OTLP exporter that pushes them to a collector. Traces and logs go over OTLP too, through `tracing-opentelemetry` and `opentelemetry-appender-tracing`. The JSON logs on stdout stay.

OTLP is off until `OTEL_EXPORTER_OTLP_ENDPOINT` or the endpoint of one signal is set. Hybridge reads the standard `OTEL_*` variables, because collectors, the OpenTelemetry Operator, and hosted backends set those names. Hybridge checks only the variables that it reads itself: the endpoints, the protocols, the service name, and the exporter of each signal. A wrong value there stops Hybridge at start, as any other wrong configuration does. The SDK and the exporter read the other variables, and they log a warning for a value that they skip. If the collector is down at run time, the SDK logs each failed export and the bridge keeps running.

The only transport is HTTP with protobuf. The OTLP specification makes it the default, and it names this transport for an SDK that supports only one. It reuses the reqwest client and rustls that Hybridge already has, so the image needs no tonic. The batch processors of the SDK export from their own threads, so the exporter uses the blocking reqwest client.

## Considered Options

- Keeping `prometheus-client` and sending only traces and logs over OTLP: rejected. Then metrics never reach a collector.
- OTLP only, without `/metrics`: rejected. A Prometheus scrape needs no collector, and the chart's ServiceMonitor depends on it.
- gRPC: rejected. It adds tonic, and some proxies and ingresses do not pass HTTP/2. If a user asks, it can come back as a second transport behind a cargo feature.
- `HYBRIDGE__OTLP__*` variables: rejected. Tools that inject the standard names then need a mapping.

## Consequences

- An update of the SDK needs no change to the checks, and a new variable works without one. The cost is that a typo in a variable of the SDK, such as the sampler, only gives a warning.
- The exporter can compress with gzip or zstd. zstd builds libzstd from C, as aws-lc-sys already builds C, and its BSD-2-Clause code is allowed in `deny.toml`.
- The SDK drops NaN, so a gauge without a known value has no series. The bridge account gauges appear once Hypixel shows how the account stands.
- The `OTEL_*` variables have no `_FILE` form, so a header with a token comes from a Secret as an environment variable.
- `/metrics` serves the Prometheus text format, not OpenMetrics, and each series has an `otel_scope_name` label.
- `/metrics` has a `target_info` series with the resource attributes, such as `service_name`, so a scraped series can be joined to the traces and logs of the same service.
- The instruments come from the global meter provider, which `Telemetry::init` sets. An instrument made before that stays a no-op, so the shared ones start on first use.
- The trace export keeps only Hybridge's own spans. A library's span can hold a secret: twilight opens a span for each Discord request whose path holds the webhook or interaction token, without the status. Each request to Discord, Hypixel, or Mojang gets a client span from Hybridge instead, such as the one from `discord::http::send`. A library's logs stay, as events of Hybridge's spans.
- An event gets a span only when the core returns actions for it, so the traces show work and not each chat line. The span attributes of Hybridge start with `hybridge.` and hold IDs, counts, fixed names, and the UUID and the name of the player whom the event is about. They never hold a token, a message, or a command argument. The one exception is a name that a command looks up: the answer names the player whom Mojang found, and a word that is no player's name stays out.
- The event span ends when the last work of its actions ends, not when the core loop moves on. So its duration is that of the whole relay, with the wait in a queue. `hybridge.event.duration` measures the core loop only.
- A full sync of the roles has a trace of its own, because it lasts far longer than the member list line that starts it. Its root span, `sync_all_links`, links to the event span and holds the read of the linked members and the role syncs that leave with that event. It ends with the last of these jobs. Role jobs that wait in the core, for room in the queue or for the end of an earlier read, go out with later events, and their spans go under those.
- The span of an action that goes through a queue starts when the worker takes its job, so it covers the work, and `hybridge.queue.wait` measures the wait. Until then the job holds the event span open, and what the action does before its turn, such as the download of a card's head, goes directly under the event span. A job that a full queue loses has no span, and its warning marks the root span above it: the event span, or `sync_all_links` for a job of a full sync.
- A line of the JSON logs on stdout that is logged inside an exported trace has `trace_id` and `span_id` as top-level fields, as the OpenTelemetry specification advises, so it leads to its span. A trace that the sampler drops gives a line no IDs. A line of the SDK itself has neither, because the SDK can log while the data of the span is locked.
- When an action fails for good, its span and the event span have the error status. The status names the kind of the error, such as the HTTP status and Discord's error code, and never the error's own text, because that can hold the body of the answer or the URL.
- The log line of such an error, and its event in the trace, hold the same text as the status. The full text goes into a second line with the target `hybridge::full_error`, which only stdout keeps, because a filter can drop a line but not one field. If the full text says no more, or can quote a token, there is no second line. The other fields of the line are exported, such as the fetch of a failed lookup, which can name the player.
- An alert is exported with its whole text, except the login prompt, whose login code only stdout and the log channel show. The alerts for a failed login and for a failed token refresh can quote an error's own text, such as a URL, so that text can reach the collector. They never quote an answer that Hybridge cannot read, because it can hold a token.
- A request that fails with a status of 400 or more has that status as `error.type`, on its span and on `http.client.request.duration`.
