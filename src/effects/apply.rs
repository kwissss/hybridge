use super::Effects;
use crate::bridge::Action;
use crate::spans::ActionSpan;
use crate::telemetry::with_action_span;

impl Effects {
    // An action that only records a metric or writes a log line has no span.
    pub async fn apply(&self, action: Action, span: Option<ActionSpan>) {
        let work = self.run(action);
        match span {
            Some(span) => with_action_span(span, work).await,
            None => work.await,
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::num::NonZeroU64;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use opentelemetry::trace::{SpanContext, SpanId, Status};
    use opentelemetry_sdk::trace::{InMemorySpanExporter, SpanData};
    use tokio::sync::mpsc;
    use tokio::sync::mpsc::error::TryRecvError;
    use tracing::Instrument;

    use crate::api::Api;
    use crate::bridge::FailedTry;
    use crate::bridge::tests::STEVE;
    use crate::bridge::tests::named_players::{command_of, linked_core};
    use crate::bridge::{
        Action, AlertKind, ByKey, Card, ChatPost, ChatText, Event, MemberSync, PostTag, ROLE_QUEUE,
        ReactionEmoji, RelayedLines, SentLine, TraceNote,
    };
    use crate::discord::application::Application;
    use crate::discord::gateway_members::GatewayMembers;
    use crate::discord::http::CurrentClient;
    use crate::discord::members::MemberFinder;
    use crate::discord::panel::PanelPoster;
    use crate::discord::post::Poster;
    use crate::discord::role_sync;
    use crate::effects::{Effects, PostJob, spawn_queue};
    use crate::heads::Heads;
    use crate::instruments::{Instruments, Queue};
    use crate::minecraft::ToMinecraft;
    use crate::networth::Networth;
    use crate::spans::{Traces, event_fields};
    use crate::telemetry::test_spans::{exporting, finished, in_a_queued_action, statuses};
    use crate::telemetry::{Traced, linked};

    // The other ends of the queues, which each hold one job.
    pub(in crate::effects) struct Queues {
        pub(in crate::effects) to_minecraft: mpsc::Receiver<ToMinecraft>,
        posts: mpsc::Receiver<PostJob>,
        _edits: mpsc::Receiver<PostJob>,
        slash_commands: mpsc::Receiver<PostJob>,
        pub(in crate::effects) priority: mpsc::UnboundedReceiver<(Event, SpanContext)>,
    }

    // No test here runs a job that sends a request.
    pub(in crate::effects) fn effects() -> (Effects, Queues) {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let client = Arc::new(CurrentClient::new("token".into()));
        let application = Arc::new(Application::new(client.clone()));
        let (to_minecraft, lines) = mpsc::channel(1);
        let (posts, queued_posts) = mpsc::channel(1);
        let (edits, queued_edits) = mpsc::channel(1);
        let (slash_commands, queued_commands) = mpsc::channel(1);
        let (priority, answers) = linked();
        let networth = Networth::start();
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
            slash_commands,
            pending_edits: Arc::default(),
            api: Api::new(ByKey::default(), networth.clone()),
            networth,
            priority,
            readiness: Arc::default(),
            panel_poster: Arc::new(PanelPoster::new(client.clone(), application)),
            member_finder: Arc::new(MemberFinder::new(client.clone())),
            role_jobs: role_sync::spawn(client, Arc::new(GatewayMembers::new()), linked().0).0,
            store_jobs: mpsc::channel(1).0,
            player_history: mpsc::channel(1).0,
            logout: mpsc::channel(1).0,
            start_minecraft: mpsc::channel(1).0,
            try_now: Arc::default(),
            stop: mpsc::channel(1).0,
            instruments: Instruments::new(),
            stopping: false,
        };
        let queues = Queues {
            to_minecraft: lines,
            posts: queued_posts,
            _edits: queued_edits,
            slash_commands: queued_commands,
            priority: answers,
        };
        (effects, queues)
    }

    // Handles an event with these actions the way the core loop does.
    pub(in crate::effects) async fn handle(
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

    pub(in crate::effects) async fn handle_one(effects: &Effects, action: Action) {
        let (mut traces, note) = (Traces::default(), TraceNote::default());
        handle(effects, &mut traces, &note, Instant::now(), vec![action]).await;
    }

    // A sync without a change needs no request.
    pub(in crate::effects) fn empty_sync() -> Action {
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

    fn commands_of(server: NonZeroU64) -> Action {
        Action::SetCommands {
            server,
            shown: true,
            raw: false,
        }
    }

    // Each job closes its span, and then its event's span has nothing open under it.
    pub(in crate::effects) async fn spans_of_jobs(
        exporter: &InMemorySpanExporter,
        spans: usize,
    ) -> Vec<SpanData> {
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

    // twilight refuses a text over Discord's limit, so the request is recorded but never sent. Only a
    // text with a code block goes out in one piece at any length.
    fn too_long_a_post() -> Action {
        let text = format!("```{}```", "x".repeat(4097));
        Action::PostChat(ChatPost {
            channel: NonZeroU64::MIN,
            lines: RelayedLines::Card(Card::new(0, None, vec![text], Vec::new())),
            pings: Vec::new(),
            relayed: Vec::new(),
        })
    }

    #[tokio::test]
    async fn the_span_of_a_post_during_a_stop_lasts_from_its_start_to_its_end() {
        let (exporter, _guard) = exporting();
        let (mut effects, _queues) = effects();
        effects.stopping = true;
        handle_one(&effects, too_long_a_post()).await;
        let spans = finished(&exporter);
        let [request, post, event] = &spans[..] else {
            panic!("{spans:?}");
        };
        assert_eq!(post.name, "post_chat");
        assert_eq!(post.parent_span_id, event.span_context.span_id());
        assert_eq!(request.parent_span_id, post.span_context.span_id());
        assert!(post.start_time <= request.start_time, "{spans:?}");
        assert!(post.end_time >= request.end_time, "{spans:?}");
        assert!(event.end_time >= post.end_time, "{spans:?}");
    }

    #[tokio::test]
    async fn a_job_that_a_full_queue_loses_marks_its_event() {
        let (exporter, _guard) = exporting();
        let (effects, _queues) = effects();
        let line = || Action::SendInGame("/gc hi".into());
        let commands = || commands_of(NonZeroU64::MIN);
        // The worker of the role jobs gets no turn before its queue is full.
        let queues = [
            (
                1,
                reaction as fn() -> Action,
                "the queue of Discord posts is full",
            ),
            (1, line, "the queue to Minecraft is full"),
            (1, commands, "the queue of slash commands is full"),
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

    #[tokio::test]
    async fn the_slash_commands_go_into_a_queue_of_their_own() {
        let (effects, mut queues) = effects();
        handle_one(&effects, commands_of(NonZeroU64::MIN)).await;
        assert!(queues.slash_commands.try_recv().is_ok());
        assert!(matches!(queues.posts.try_recv(), Err(TryRecvError::Empty)));
    }

    #[tokio::test]
    async fn slash_commands_that_a_full_queue_loses_answer_as_failed() {
        let (effects, mut queues) = effects();
        let lost = NonZeroU64::new(2).unwrap();
        handle_one(&effects, commands_of(NonZeroU64::MIN)).await;
        assert!(queues.priority.try_recv().is_err(), "the first one waits");
        handle_one(&effects, commands_of(lost)).await;
        let (answer, _) = queues.priority.try_recv().expect("an answer");
        let failed = Event::CommandsFailed {
            server: lost,
            shown: true,
        };
        assert_eq!(answer, failed);
        assert!(queues.priority.try_recv().is_err(), "one answer");
    }

    #[tokio::test]
    async fn an_alert_about_a_failed_try_whose_post_is_lost_gives_the_try_back() {
        let (effects, mut queues) = effects();
        let card = |text: &str| Card::new(0, None, vec![text.to_string()], Vec::new());
        let refused = || FailedTry::Connect("Connection refused".into());
        let alert = |text, failed_try| Action::Alert {
            tag: None,
            failed_try,
            channel: Some(NonZeroU64::MIN),
            card: card(text),
            kind: AlertKind::Problem,
            role: None,
        };
        handle_one(&effects, alert("first", None)).await;
        assert!(queues.priority.try_recv().is_err(), "the first one waits");
        handle_one(&effects, alert("second", Some(refused()))).await;
        let (lost, _) = queues.priority.try_recv().expect("an event");
        assert_eq!(lost, Event::AlertLost(refused()));
        handle_one(&effects, alert("third", None)).await;
        assert!(queues.priority.try_recv().is_err(), "an alert about no try");
        let audit = Action::Audit {
            channel: Some(NonZeroU64::MIN),
            card: card("fourth"),
        };
        handle_one(&effects, audit).await;
        assert!(queues.priority.try_recv().is_err(), "an audit entry");
    }

    fn tagged_alert(channel: Option<NonZeroU64>) -> Action {
        Action::Alert {
            tag: Some(PostTag::default()),
            failed_try: None,
            channel,
            card: Card::new(0, None, vec!["lost".into()], Vec::new()),
            kind: AlertKind::Invitation,
            role: None,
        }
    }

    fn failed() -> Event {
        Event::Posted {
            tag: PostTag::default(),
            message: None,
        }
    }

    #[tokio::test]
    async fn a_tagged_alert_that_a_full_queue_loses_answers_as_failed() {
        let (effects, mut queues) = effects();
        let channel = Some(NonZeroU64::MIN);
        handle_one(&effects, tagged_alert(channel)).await;
        assert!(queues.priority.try_recv().is_err(), "the first one waits");
        handle_one(&effects, tagged_alert(channel)).await;
        let (answer, _) = queues.priority.try_recv().expect("an answer");
        assert_eq!(answer, failed());
        assert!(queues.priority.try_recv().is_err(), "one answer");
    }

    #[tokio::test]
    async fn a_tagged_alert_without_a_channel_answers_as_failed() {
        let (effects, mut queues) = effects();
        handle_one(&effects, tagged_alert(None)).await;
        let (answer, _) = queues.priority.try_recv().expect("an answer");
        assert_eq!(answer, failed());
        assert!(queues.priority.try_recv().is_err(), "one answer");
        assert!(queues.posts.try_recv().is_err(), "no post");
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

    // The attributes of the event's span and those of its actions' spans. The actions do not run,
    // because some send a request.
    fn exported(name: &'static str, event: Event) -> (Vec<(String, String)>, String) {
        let (exporter, _guard) = exporting();
        let (mut core, now) = linked_core();
        let fields = event_fields(&event);
        let (actions, note) = core.handle_traced(event, now);
        let mut traces = Traces::default();
        let span = traces
            .event(name, fields, &actions, SpanContext::NONE, &note, now)
            .expect("the event has actions");
        span.in_scope(|| {
            for action in &actions {
                drop(traces.action(action, &note, now).map(|span| span.start()));
            }
        });
        drop(span);
        let mut spans = finished(&exporter);
        let event = spans.pop().expect("the event's span ends last");
        let mut attributes: Vec<_> = (event.attributes.iter())
            .filter(|attribute| attribute.key.as_str().starts_with("hybridge."))
            .map(|attribute| (attribute.key.to_string(), attribute.value.to_string()))
            .collect();
        attributes.sort();
        (attributes, format!("{event:?} {spans:?}"))
    }

    fn attributes(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        (expected.iter())
            .map(|&(key, value)| (key.into(), value.into()))
            .collect()
    }

    #[test]
    fn the_span_of_a_chat_line_names_its_author_and_nothing_that_they_typed() {
        for (text, command) in [("hello banana", None), ("!level banana", Some("level"))] {
            let line = Event::ChatLine(ChatText {
                text: format!("Guild > [VIP] Steve [Member]: {text}"),
                colors: Vec::new(),
                sender: None,
            });
            let (exported, spans) = exported("chat_line", line);
            let mut expected: Vec<_> = (command.iter())
                .map(|&command| ("hybridge.command", command))
                .collect();
            expected.extend([
                ("hybridge.minecraft.line.kind", "guild_chat"),
                ("hybridge.player.name", "Steve"),
                ("hybridge.player.uuid", STEVE.as_str()),
            ]);
            assert_eq!(exported[1..], attributes(&expected), "{text}");
            assert_eq!(exported[0].0, "hybridge.actions");
            assert!(!spans.contains("banana"), "{text}: {spans}");
        }
    }

    #[test]
    fn the_span_of_a_slash_command_names_its_linked_member_and_no_argument() {
        for (command, arguments) in [("nextrank", &["banana"][..]), ("kick", &["Alex", "banana"])] {
            let (exported, spans) = exported("slash_command", command_of(7, command, arguments));
            let expected = [
                ("hybridge.command", command),
                ("hybridge.discord.channel.id", "44"),
                ("hybridge.discord.interaction.control", command),
                ("hybridge.discord.interaction.id", "500"),
                ("hybridge.discord.interaction.kind", "ApplicationCommand"),
                ("hybridge.player.name", "Steve"),
                ("hybridge.player.uuid", STEVE.as_str()),
            ];
            assert_eq!(exported[1..], attributes(&expected), "{command}");
            assert_eq!(exported[0].0, "hybridge.actions");
            assert!(!spans.contains("banana"), "{command}: {spans}");
        }
    }
}
