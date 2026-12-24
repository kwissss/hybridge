use tracing::Instrument;

use super::Effects;
use crate::bridge::{Action, PanelResponse, Response};
use crate::spans::ActionSpan;
use crate::telemetry::while_queued;

impl Effects {
    // The span of an action whose work waits in a queue starts with that work. An action that only
    // records a metric or writes a log line has no span.
    pub async fn apply(&self, action: Action, span: Option<ActionSpan>) {
        let queued = self.queues(&action);
        let work = self.run(action, queued);
        match span {
            Some(span) if queued => while_queued(span, work).await,
            Some(span) => work.instrument(span.start()).await,
            None => work.await,
        }
    }

    // Whether the work of the action waits in a queue whose jobs carry the action's span.
    fn queues(&self, action: &Action) -> bool {
        match action {
            Action::SaveSetting(_)
            | Action::ForgetSettings(_)
            | Action::RecordChange(_)
            | Action::BackUp { .. }
            | Action::Save(_)
            | Action::SendInGame(_)
            | Action::SyncRoles { .. }
            | Action::ReadLinkedMembers { .. }
            | Action::ReadNicknames { .. }
            | Action::EditPanel { .. }
            | Action::EditResponse { .. } => true,
            Action::PanelRespond {
                response: PanelResponse::Update(_),
                ..
            }
            | Action::Respond {
                response: Response::UpdateCard(_),
                ..
            } => self.edits_pending(),
            // A stop sends its own posts at once.
            Action::PostChat(_)
            | Action::PostCard { .. }
            | Action::Reply { .. }
            | Action::Post { .. }
            | Action::SetCommands { .. }
            | Action::AddReaction { .. }
            | Action::RemoveReaction { .. }
            | Action::DeleteMessage { .. }
            | Action::DirectMessage { .. }
            | Action::EditMessage { .. }
            | Action::LinkNotice { .. }
            | Action::Alert {
                channel: Some(_), ..
            }
            | Action::Audit {
                channel: Some(_), ..
            } => !self.stopping,
            Action::Alert { channel: None, .. }
            | Action::Audit { channel: None, .. }
            | Action::PanelRespond { .. }
            | Action::Respond { .. }
            | Action::PrepareWebhook(_)
            | Action::Logout
            | Action::ReconnectMinecraft
            | Action::StartMinecraft
            | Action::Stop(_)
            | Action::Fetch(_)
            | Action::UploadHeadEmoji { .. }
            | Action::DeleteEmoji { .. }
            | Action::UploadMark { .. }
            | Action::FindMember { .. }
            | Action::ReadServerMembers { .. }
            | Action::SetAccountState(_)
            | Action::RelayedToGame(_)
            | Action::MessageLost(_)
            | Action::AnsweredLate { .. }
            | Action::LogUnhandled { .. }
            | Action::LogCutList(_)
            | Action::SetReadiness(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use opentelemetry::KeyValue;
    use opentelemetry::trace::{SpanContext, SpanId, Status};
    use opentelemetry_sdk::trace::{InMemorySpanExporter, SpanData};
    use tokio::sync::mpsc;
    use tracing::Instrument;
    use twilight_http::Client;

    use crate::api::Api;
    use crate::bridge::{Action, MemberSync, ROLE_QUEUE, ReactionEmoji, SentLine, TraceNote};
    use crate::discord::application::Application;
    use crate::discord::members::MemberFinder;
    use crate::discord::panel::PanelPoster;
    use crate::discord::post::Poster;
    use crate::discord::role_sync;
    use crate::effects::{Effects, PostJob, spawn_queue};
    use crate::heads::Heads;
    use crate::instruments::{Instruments, Queue};
    use crate::minecraft::ToMinecraft;
    use crate::spans::Traces;
    use crate::telemetry::test_spans::{exporting, finished, in_a_queued_action, statuses};
    use crate::telemetry::{Traced, linked};

    // The other ends of the queues, which each hold one job.
    struct Queues {
        to_minecraft: mpsc::Receiver<ToMinecraft>,
        _posts: mpsc::Receiver<PostJob>,
        _edits: mpsc::Receiver<PostJob>,
    }

    // No test here runs a job that sends a request.
    fn effects() -> (Effects, Queues) {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let client = Arc::new(Client::new("token".into()));
        let application = Arc::new(Application::new(client.clone()));
        let (to_minecraft, lines) = mpsc::channel(1);
        let (posts, queued_posts) = mpsc::channel(1);
        let (edits, queued_edits) = mpsc::channel(1);
        let effects = Effects {
            to_minecraft,
            poster: Arc::new(Poster::new(
                client.clone(),
                Heads::new(),
                application.clone(),
                None,
            )),
            posts,
            edits,
            pending_edits: Arc::default(),
            api: Api::new(None),
            priority: linked().0,
            readiness: Arc::default(),
            panel_poster: Arc::new(PanelPoster::new(client.clone(), application)),
            member_finder: Arc::new(MemberFinder::new(client.clone())),
            role_jobs: role_sync::spawn(client, linked().0).0,
            store_jobs: mpsc::channel(1).0,
            logout: mpsc::channel(1).0,
            start_minecraft: mpsc::channel(1).0,
            stop: mpsc::channel(1).0,
            instruments: Instruments::new(),
            stopping: false,
        };
        let queues = Queues {
            to_minecraft: lines,
            _posts: queued_posts,
            _edits: queued_edits,
        };
        (effects, queues)
    }

    // Handles an event with these actions the way the core loop does.
    async fn handle(
        effects: &Effects,
        traces: &mut Traces,
        note: &TraceNote,
        now: Instant,
        actions: Vec<Action>,
    ) {
        let event = traces
            .event("tick", Vec::new(), &actions, SpanContext::NONE, note, now)
            .expect("the event has a span");
        async {
            for action in actions {
                let span = traces.action(&action, note, now);
                effects.apply(action, span).await;
            }
        }
        .instrument(event)
        .await;
    }

    async fn handle_one(effects: &Effects, action: Action) {
        let (mut traces, note) = (Traces::default(), TraceNote::default());
        handle(effects, &mut traces, &note, Instant::now(), vec![action]).await;
    }

    // A sync without a change needs no request.
    fn empty_sync() -> Action {
        Action::SyncRoles(MemberSync {
            server: None,
            member: NonZeroU64::MIN,
            add: Vec::new(),
            remove: Vec::new(),
            nickname: None,
            roles_keeping_name: Vec::new(),
            in_run: false,
            reason: "a test".into(),
        })
    }

    fn reaction() -> Action {
        Action::AddReaction {
            channel: NonZeroU64::MIN,
            message: NonZeroU64::MIN,
            emoji: ReactionEmoji::Unicode("✅"),
        }
    }

    // Each job closes its span, and then its event's span has nothing open under it.
    async fn spans_of_jobs(exporter: &InMemorySpanExporter, spans: usize) -> Vec<SpanData> {
        tokio::time::timeout(Duration::from_secs(5), async {
            while finished(exporter).len() < spans {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the jobs end");
        finished(exporter)
    }

    fn assert_the_second_starts_after_the_first(spans: &[SpanData], action: &str) {
        let jobs: Vec<_> = spans.iter().filter(|span| span.name == action).collect();
        let events: Vec<_> = (spans.iter())
            .filter(|span| span.parent_span_id == SpanId::INVALID)
            .collect();
        let ([first, second], [_, event]) = (&jobs[..], &events[..]) else {
            panic!("{spans:?}");
        };
        assert!(second.start_time >= first.end_time, "{first:?} {second:?}");
        assert_eq!(second.parent_span_id, event.span_context.span_id());
        assert!(event.end_time >= second.end_time, "{event:?} {second:?}");
    }

    #[tokio::test]
    async fn the_span_of_a_role_job_starts_after_the_job_ahead() {
        let (exporter, _guard) = exporting();
        let (effects, _queues) = effects();
        for _ in 0..2 {
            handle_one(&effects, empty_sync()).await;
        }
        let spans = spans_of_jobs(&exporter, 4).await;
        assert_the_second_starts_after_the_first(&spans, "sync_roles");
    }

    #[tokio::test]
    async fn the_span_of_a_post_starts_after_the_post_ahead() {
        let (exporter, _guard) = exporting();
        let (jobs, worker) = spawn_queue();
        for _ in 0..2 {
            in_a_queued_action(async {
                let post = Traced::current(tokio::task::yield_now()).run(Queue::Posts);
                assert!(jobs.try_send(Box::pin(post)).is_ok());
            })
            .await;
        }
        drop(jobs);
        worker.await.expect("the queue ends");
        assert_the_second_starts_after_the_first(&finished(&exporter), "prepare_webhook");
    }

    #[tokio::test]
    async fn a_job_that_a_full_queue_loses_marks_its_event() {
        let (exporter, _guard) = exporting();
        let (effects, _queues) = effects();
        let line = || Action::SendInGame("/gc hi".into());
        // The worker of the role jobs gets no turn before its queue is full.
        let queues = [
            (
                1,
                reaction as fn() -> Action,
                "the queue of Discord posts is full",
            ),
            (1, line, "the queue to Minecraft is full"),
            (ROLE_QUEUE, empty_sync, "the role sync queue is full"),
        ];
        for (room, job, error) in queues {
            for _ in 0..room {
                handle_one(&effects, job()).await;
            }
            exporter.reset();
            handle_one(&effects, job()).await;
            assert_eq!(statuses(&exporter), [("tick".into(), Status::error(error))]);
        }
    }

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

    #[tokio::test]
    async fn the_end_of_a_guild_command_links_to_the_span_of_its_line() {
        let (exporter, _guard) = exporting();
        let (effects, mut queues) = effects();
        let (mut traces, sent) = (Traces::default(), Instant::now());
        let line = TraceNote {
            sent: Some(SentLine {
                kind: "g online",
                queued: None,
            }),
            ..TraceNote::default()
        };
        let action = Action::SendInGame("/g online".into());
        handle(&effects, &mut traces, &line, sent, vec![action]).await;
        let Some(ToMinecraft::Send(line)) = queues.to_minecraft.recv().await else {
            panic!("the line is in the queue");
        };
        drop(line.start(Queue::ToMinecraft));
        let end = TraceNote {
            ended: vec![sent],
            ..TraceNote::default()
        };
        let later = sent + Duration::from_secs(1);
        handle(&effects, &mut traces, &end, later, Vec::new()).await;
        let spans = finished(&exporter);
        let [send, _, end] = &spans[..] else {
            panic!("{spans:?}");
        };
        assert_eq!(send.name, "send_in_game");
        assert_eq!(end.links.len(), 1);
        assert_eq!(end.links[0].span_context, send.span_context);
    }
}
