use tracing::info;

use super::player_log::parts;
use crate::bridge::{KeyRequest, Person};

const TEXT: &str = "a request with a Hypixel key goes out";

// The JSON format copies the fields of the current span and the ID of its trace into a line, also into
// one without a parent. They can name who was looked up, whom this line must not name, so a task
// without a span writes it.
pub(super) fn write(request: KeyRequest) {
    tokio::spawn(async move { log(&request) });
}

// tracing leaves a field with the value None out of the line.
fn log(KeyRequest { kind, key, cause }: &KeyRequest) {
    let (request, key, cause_name) = (kind, key.name(), cause.name());
    match cause.asked_by() {
        Some(Person::Discord(member)) => {
            info!(request, key, cause = cause_name, discord_user = %member, "{TEXT}");
        }
        Some(Person::Game(player)) => {
            let (player_uuid, player_name) = parts(&player);
            info!(
                request,
                key,
                cause = cause_name,
                player_uuid,
                player_name,
                "{TEXT}"
            );
        }
        None => info!(request, key, cause = cause_name, "{TEXT}"),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, pipe};

    use opentelemetry::trace::SpanContext;
    use serde_json::{Value, json};
    use tracing::Instrument;

    use crate::bridge::Action;
    use crate::bridge::tests::STEVE;
    use crate::bridge::tests::request_causes::level_of_polarblunk;
    use crate::effects::apply::tests::effects;
    use crate::instruments::event_name;
    use crate::spans::{Traces, event_fields};
    use crate::telemetry::test_spans::logging_to;

    // The lines on stdout, written while the bridge handles the events the way the core loop does.
    // The other actions do not run, because some send a request.
    async fn logged(in_the_game: bool) -> Vec<Value> {
        let (mut read, stdout) = pipe().expect("a pipe opens");
        let guard = logging_to(stdout);
        let (effects, _queues) = effects();
        let (mut core, now, events) = level_of_polarblunk(in_the_game);
        let mut traces = Traces::default();
        for event in events {
            let (name, fields) = (event_name(&event), event_fields(&event));
            let (actions, note) = core.handle_traced(event, now);
            let span = traces
                .event(name, fields, &actions, SpanContext::NONE, &note, now)
                .expect("each event has actions");
            async {
                for action in actions {
                    if matches!(action, Action::LogKeyRequest(_)) {
                        let span = traces.action(&action, &note, now);
                        effects.apply(action, span).await;
                    }
                }
            }
            .instrument(span)
            .await;
            tokio::task::yield_now().await;
        }
        // Its end closes the pipe, so the read ends.
        drop(guard);
        let mut lines = String::new();
        read.read_to_string(&mut lines).expect("the lines are text");
        (lines.lines())
            .map(|line| serde_json::from_str(line).expect("a line is JSON"))
            .collect()
    }

    // Each line is compared whole, so it holds nothing of PolarBlunk and no ID of the trace, whose
    // spans name them.
    #[tokio::test]
    async fn the_whole_line_names_who_asked_and_not_who_was_looked_up() {
        let member = json!({"discord_user": "9"});
        let steve = json!({"player_uuid": STEVE.as_str(), "player_name": "Steve"});
        for (in_the_game, person) in [(false, member), (true, steve)] {
            let expected = ["guild", "application"].map(|key| {
                let mut fields = json!({
                    "message": "a request with a Hypixel key goes out",
                    "request": "profiles",
                    "key": key,
                    "cause": "level",
                });
                let person = person.as_object().expect("fields").clone();
                fields.as_object_mut().expect("fields").extend(person);
                json!({
                    "level": "INFO",
                    "target": "hybridge::effects::key_requests",
                    "fields": fields,
                })
            });
            let mut lines = logged(in_the_game).await;
            for line in &mut lines {
                let time = line.as_object_mut().expect("a line").remove("timestamp");
                assert!(time.is_some(), "{line}");
            }
            assert_eq!(lines, expected);
        }
    }
}
