use super::*;

#[test]
fn otel_variables_that_hybridge_reads_take_their_standard_values() {
    let cases = [
        (
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "https://collector.example:4318",
        ),
        (
            "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT",
            "http://mimir/otlp/v1/metrics",
        ),
        ("OTEL_EXPORTER_OTLP_LOGS_PROTOCOL", "HTTP/protobuf"),
        ("OTEL_TRACES_EXPORTER", "None"),
    ];
    for (var, value) in cases {
        run(&[TOKEN, CHANNEL, (var, value)], &[]).unwrap_or_else(|e| panic!("{var}: {e:?}"));
    }
}

#[test]
fn a_wrong_otel_variable_that_hybridge_reads_stops_the_start() {
    let cases = [
        (
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "collector:4318",
            "an http or https URL",
        ),
        (
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "grpc://collector:4317",
            "an http or https URL",
        ),
        (
            "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT",
            "http://",
            "an http or https URL",
        ),
        (
            "OTEL_EXPORTER_OTLP_METRICS_PROTOCOL",
            "grpc",
            "http/protobuf",
        ),
        ("OTEL_LOGS_EXPORTER", "console", "otlp or none"),
    ];
    for (var, value, expected) in cases {
        let errors = run(&[TOKEN, CHANNEL, (var, value)], &[]).unwrap_err();
        assert_eq!(
            errors,
            [ConfigError::Invalid {
                source: env_source(var),
                expected,
            }],
            "{var}={value}"
        );
    }
}

// The SDK reads these itself and warns about a value that it skips.
#[test]
fn other_otel_variables_go_to_the_sdk_unchecked() {
    let config = run(
        &[
            TOKEN,
            CHANNEL,
            ("OTEL_TRACES_SAMPLER", "not_a_sampler"),
            ("OTEL_BSP_SCHEDULE_DELAY", "soon"),
        ],
        &[],
    )
    .unwrap();
    let rows = config.rows();
    assert!(rows.contains(&(
        "otel.traces_sampler".into(),
        "not_a_sampler".into(),
        "OTEL_TRACES_SAMPLER".into()
    )));
}

#[test]
fn rows_show_the_otel_variables_that_are_set_without_headers() {
    let config = run(
        &[
            TOKEN,
            CHANNEL,
            ENDPOINT,
            ("OTEL_EXPORTER_OTLP_HEADERS", "Authorization=Bearer s3cret"),
            ("OTEL_EXPORTER_OTLP_TRACES_TIMEOUT", "2500"),
            ("OTEL_BSP_SCHEDULE_DELAY", ""),
        ],
        &[],
    )
    .unwrap();
    let rows = config.rows();
    let row = |key: &str| {
        rows.iter()
            .find(|row| row.0 == key)
            .map(|(_, value, source)| (value.as_str(), source.as_str()))
    };
    assert_eq!(
        row("otel.exporter_otlp_endpoint"),
        Some(("http://collector:4318", "OTEL_EXPORTER_OTLP_ENDPOINT"))
    );
    assert_eq!(
        row("otel.exporter_otlp_headers"),
        Some(("[hidden]", "OTEL_EXPORTER_OTLP_HEADERS"))
    );
    assert_eq!(
        row("otel.exporter_otlp_traces_timeout"),
        Some(("2500", "OTEL_EXPORTER_OTLP_TRACES_TIMEOUT"))
    );
    assert_eq!(row("otel.bsp_schedule_delay"), None);
    let without_otel = run(&[TOKEN, CHANNEL], &[]).unwrap().rows();
    let mut expected: Vec<&str> = without_otel.iter().map(|row| row.0.as_str()).collect();
    expected.extend([
        "otel.exporter_otlp_headers",
        "otel.exporter_otlp_traces_timeout",
    ]);
    expected.sort();
    let mut keys: Vec<&str> = rows.iter().map(|row| row.0.as_str()).collect();
    keys.sort();
    assert_eq!(keys, expected);
    assert!(!format!("{rows:?}").contains("s3cret"));
}

#[test]
fn otlp_exports_a_signal_with_an_endpoint_unless_its_exporter_is_none() {
    type Case<'a> = (&'a str, &'a [(&'a str, &'a str)], [bool; 3]);
    let cases: &[Case] = &[
        ("no endpoint", &[TOKEN, CHANNEL], [false; 3]),
        (
            "empty endpoint counts as unset",
            &[TOKEN, CHANNEL, ("OTEL_EXPORTER_OTLP_ENDPOINT", "")],
            [false; 3],
        ),
        ("endpoint", &[TOKEN, CHANNEL, ENDPOINT], [true; 3]),
        (
            "logs turned off",
            &[TOKEN, CHANNEL, ENDPOINT, ("OTEL_LOGS_EXPORTER", "none")],
            [true, true, false],
        ),
        (
            "exporter without endpoint",
            &[TOKEN, CHANNEL, ("OTEL_TRACES_EXPORTER", "otlp")],
            [false; 3],
        ),
        (
            "an endpoint for traces only",
            &[
                TOKEN,
                CHANNEL,
                (
                    "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
                    "http://tempo:4318/v1/traces",
                ),
            ],
            [true, false, false],
        ),
        (
            "exporter names in any case",
            &[
                TOKEN,
                CHANNEL,
                ENDPOINT,
                ("OTEL_TRACES_EXPORTER", "OTLP"),
                ("OTEL_METRICS_EXPORTER", "None"),
            ],
            [true, false, true],
        ),
        (
            "the one protocol named",
            &[
                TOKEN,
                CHANNEL,
                ENDPOINT,
                ("OTEL_EXPORTER_OTLP_PROTOCOL", "HTTP/Protobuf"),
            ],
            [true; 3],
        ),
    ];
    for (name, env, expected) in cases {
        let config = run(env, &[]).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let otlp = &config.otlp;
        assert_eq!(
            [otlp.traces(), otlp.metrics(), otlp.logs()],
            *expected,
            "{name}"
        );
    }
}
