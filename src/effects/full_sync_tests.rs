use std::num::NonZeroU64;
use std::time::Instant;

use opentelemetry::KeyValue;
use opentelemetry::trace::{SpanId, Status};

use super::Effects;
use super::apply::tests::{effects, empty_sync, handle, handle_one, spans_of_jobs};
use crate::bridge::{Action, ROLE_QUEUE, TraceNote};
use crate::instruments::Queue;
use crate::minecraft::ToMinecraft;
use crate::spans::Traces;
use crate::telemetry::test_spans::{exporting, finished, statuses};

// The event that completes a member list, with two role syncs and a line to the game. The core
// names no server here, so the read of the members sends no request.
async fn start_full_sync(effects: &Effects) {
    let note = TraceNote {
        full_sync: true,
        ..TraceNote::default()
    };
    let read = Action::ReadLinkedMembers {
        server: None,
        members: vec![NonZeroU64::MIN],
    };
    let line = Action::SendInGame("/g online".into());
    let actions = vec![read, empty_sync(), line, empty_sync()];
    let mut traces = Traces::default();
    handle(effects, &mut traces, &note, Instant::now(), actions).await;
}

#[tokio::test]
async fn a_full_sync_has_a_trace_of_its_own_that_links_to_its_event() {
    let (exporter, _guard) = exporting();
    let (effects, mut queues) = effects();
    start_full_sync(&effects).await;
    // The role worker has no turn before the line ends.
    let Ok(ToMinecraft::Send(line)) = queues.to_minecraft.try_recv() else {
        panic!("the line is in the queue");
    };
    drop(line.start(Queue::ToMinecraft));
    let ended = finished(&exporter);
    let [line, event] = &ended[..] else {
        panic!("the event waits for the role jobs: {ended:?}");
    };
    assert_eq!(event.name, "tick");
    assert_eq!(line.parent_span_id, event.span_context.span_id());

    let spans = spans_of_jobs(&exporter, 6).await;
    let [_, _, jobs @ .., root] = &spans[..] else {
        panic!("{spans:?}");
    };
    assert_eq!(root.name, "sync_all_links");
    assert_eq!(root.parent_span_id, SpanId::INVALID);
    assert_ne!(root.span_context.trace_id(), event.span_context.trace_id());
    assert_eq!(root.links.len(), 1);
    assert_eq!(root.links[0].span_context, event.span_context);
    assert!(
        (root.attributes).contains(&KeyValue::new("hybridge.actions", 3)),
        "{root:?}"
    );
    let names: Vec<_> = jobs.iter().map(|job| job.name.as_ref()).collect();
    assert_eq!(names, ["read_linked_members", "sync_roles", "sync_roles"]);
    for job in jobs {
        assert_eq!(job.parent_span_id, root.span_context.span_id());
        assert!(root.end_time >= job.end_time, "{root:?} {job:?}");
    }
}

#[tokio::test]
async fn a_job_of_a_full_sync_that_the_full_queue_loses_marks_the_full_sync() {
    let (exporter, _guard) = exporting();
    let (effects, queues) = effects();
    // The worker of the role jobs gets no turn before its queue is full.
    for _ in 0..ROLE_QUEUE {
        handle_one(&effects, empty_sync()).await;
    }
    exporter.reset();
    start_full_sync(&effects).await;
    let failed = Status::error("the role sync queue is full");
    assert_eq!(statuses(&exporter), [("sync_all_links".into(), failed)]);
    drop(queues);
    assert_eq!(
        statuses(&exporter).last(),
        Some(&("tick".into(), Status::Unset))
    );
}
