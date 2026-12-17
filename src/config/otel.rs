use std::collections::BTreeMap;

use axum::http::Uri;

use super::{ConfigError, Source};

// The standard OpenTelemetry variables. Hybridge checks only the ones that it reads itself. The
// SDK and the OTLP exporter read the others, and they log a warning for a value that they skip.
#[derive(Debug)]
pub struct Otlp {
    pub service_name: String,
    traces: bool,
    metrics: bool,
    logs: bool,
    rows: Vec<(String, String, String)>,
}

impl Otlp {
    pub fn traces(&self) -> bool {
        self.traces
    }

    pub fn metrics(&self) -> bool {
        self.metrics
    }

    pub fn logs(&self) -> bool {
        self.logs
    }

    pub(super) fn rows(&self) -> &[(String, String, String)] {
        &self.rows
    }
}

#[derive(Clone, Copy)]
enum Check {
    Endpoint,
    Protocol,
    Exporter,
    Text,
}

impl Check {
    fn accepts(self, text: &str) -> bool {
        let one_of = |names: &[&str]| names.iter().any(|name| text.eq_ignore_ascii_case(name));
        match self {
            Check::Endpoint => text.parse::<Uri>().is_ok_and(|uri| {
                matches!(uri.scheme_str(), Some("http" | "https")) && uri.host().is_some()
            }),
            Check::Protocol => one_of(&["http/protobuf"]),
            Check::Exporter => one_of(&["otlp", "none"]),
            Check::Text => true,
        }
    }

    fn expected(self) -> &'static str {
        match self {
            Check::Endpoint => "an http or https URL",
            Check::Protocol => "http/protobuf",
            Check::Exporter => "otlp or none",
            Check::Text => "a string",
        }
    }
}

// The start log shows these with their defaults, and the other OTEL variables only when they
// are set.
const SHOWN: [(&str, Check, &str); 6] = [
    ("OTEL_EXPORTER_OTLP_ENDPOINT", Check::Endpoint, "none"),
    (
        "OTEL_EXPORTER_OTLP_PROTOCOL",
        Check::Protocol,
        "http/protobuf",
    ),
    ("OTEL_SERVICE_NAME", Check::Text, "hybridge"),
    ("OTEL_TRACES_EXPORTER", Check::Exporter, "otlp"),
    ("OTEL_METRICS_EXPORTER", Check::Exporter, "otlp"),
    ("OTEL_LOGS_EXPORTER", Check::Exporter, "otlp"),
];

// The endpoint of a signal turns its export on, and this build sends one protocol.
const PER_SIGNAL: [(&str, Check); 6] = [
    ("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", Check::Endpoint),
    ("OTEL_EXPORTER_OTLP_METRICS_ENDPOINT", Check::Endpoint),
    ("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT", Check::Endpoint),
    ("OTEL_EXPORTER_OTLP_TRACES_PROTOCOL", Check::Protocol),
    ("OTEL_EXPORTER_OTLP_METRICS_PROTOCOL", Check::Protocol),
    ("OTEL_EXPORTER_OTLP_LOGS_PROTOCOL", Check::Protocol),
];

fn row(var: &str, value: String, source: Source) -> (String, String, String) {
    let name = format!("otel.{}", var["OTEL_".len()..].to_lowercase());
    (name, value, source.to_string())
}

pub(super) fn resolve(env: &BTreeMap<String, String>, errors: &mut Vec<ConfigError>) -> Otlp {
    // OpenTelemetry treats an empty variable as unset.
    let set = |var: &str| env.get(var).filter(|text| !text.is_empty());
    let mut checked = |var: &str, check: Check| -> Option<&String> {
        let text = set(var)?;
        if check.accepts(text) {
            return Some(text);
        }
        errors.push(ConfigError::Invalid {
            source: Source::Env { var: var.into() },
            expected: check.expected(),
        });
        None
    };
    let mut rows = Vec::new();
    for (var, check, default) in SHOWN {
        rows.push(match checked(var, check) {
            Some(text) => row(var, text.clone(), Source::Env { var: var.into() }),
            None => row(var, default.into(), Source::Default),
        });
    }
    let others = env.iter().filter(|(var, text)| {
        var.starts_with("OTEL_")
            && !text.is_empty()
            && !SHOWN.iter().any(|(shown, _, _)| shown == var)
    });
    for (var, text) in others {
        if let Some((_, check)) = PER_SIGNAL.iter().find(|(signal_var, _)| signal_var == var)
            && checked(var, *check).is_none()
        {
            continue;
        }
        // Headers carry tokens.
        let value = if var.contains("HEADERS") {
            "[hidden]".into()
        } else {
            text.clone()
        };
        rows.push(row(var, value, Source::Env { var: var.clone() }));
    }
    // A signal goes to its own endpoint, or to the shared one.
    let exports = |signal: &str| {
        let endpoint = set("OTEL_EXPORTER_OTLP_ENDPOINT").is_some()
            || set(&format!("OTEL_EXPORTER_OTLP_{signal}_ENDPOINT")).is_some();
        let off = set(&format!("OTEL_{signal}_EXPORTER"))
            .is_some_and(|exporter| exporter.eq_ignore_ascii_case("none"));
        endpoint && !off
    };
    Otlp {
        service_name: set("OTEL_SERVICE_NAME").map_or_else(|| "hybridge".into(), Clone::clone),
        traces: exports("TRACES"),
        metrics: exports("METRICS"),
        logs: exports("LOGS"),
        rows,
    }
}
