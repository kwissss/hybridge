use super::approvals::{SECOND_OFFICER, posted_request, press_by, with_approval};
use super::invites::{INVITED, named, prefix_invite};
use super::member_card_buttons::{card_line, officer_presses, officer_submits, steve_picked};
use super::moderation::{KICKED, officer_slash, press, submit};
use super::*;

const UNMUTED: &str = "[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] Steve";
const DEMOTED: &str = "[VIP] Steve was demoted from Officer to Member";

// Where an answer to the officer goes.
#[derive(Debug, PartialEq)]
enum Kind {
    Private,
    Update,
    Deferred,
    Edit,
    // The card of the approval request.
    Request,
    Reply,
    Form,
    // The member card's line, on the redrawn panel.
    Card(String),
}

// The answers to the officer, without the audit entries, posts, saves, and game lines.
fn kinds(actions: &[Action]) -> Vec<Kind> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Respond { response, .. } => match response {
                Response::PrivateCard(_) => Some(Kind::Private),
                Response::UpdateCard(_) => Some(Kind::Update),
                Response::Deferred { .. } => Some(Kind::Deferred),
                Response::Modal { .. } => Some(Kind::Form),
                Response::Card(_) | Response::Suggestions(_) | Response::Unchanged => None,
            },
            Action::EditResponse { .. } => Some(Kind::Edit),
            Action::EditMessage { .. } => Some(Kind::Request),
            Action::Reply { .. } => Some(Kind::Reply),
            Action::PanelRespond {
                response: PanelResponse::Update(panel),
                ..
            }
            | Action::EditPanel { panel, .. } => Some(Kind::Card(card_line(panel))),
            _ => None,
        })
        .collect()
}

#[test]
fn a_slash_command_answers_privately_and_edits_the_answer_that_waits() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let asked = core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    assert_eq!(kinds(&asked), [Kind::Private], "question");

    let (mut core, now) = ranked_core_with(ranked_kept());
    let ran = core.handle(officer_slash("unmute", &["Steve"], "t1"), now);
    assert_eq!(kinds(&ran), [Kind::Deferred], "run");
    let answered = after_the_wait(&mut core, line(UNMUTED), now);
    assert_eq!(kinds(&answered), [Kind::Edit], "outcome");

    let (mut core, now) = ranked_core_with(ranked_kept());
    let waited = core.handle(officer_slash("promote", &["Alex"], "t1"), now);
    assert_eq!(kinds(&waited), [Kind::Deferred], "wait for Mojang");
    let refused = core.handle(no_player("alex"), now);
    assert_eq!(kinds(&refused), [Kind::Edit], "refusal after the wait");

    let (mut core, now) = ranked_core_with((with_approval(), ranked_kept()));
    let waits = core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    assert_eq!(kinds(&waits), [Kind::Private], "approval request");

    let (mut core, now) = ranked_core_with((settings().with_kick_limit(Some(0)), ranked_kept()));
    let refused = core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    assert_eq!(kinds(&refused), [Kind::Private], "refusal");
}

#[test]
fn a_command_with_the_prefix_answers_with_replies_in_the_channel() {
    let (mut core, now) = ready_core_with(named());
    let refused = core.handle(prefix_invite("Steve", &[]), now);
    assert_eq!(kinds(&refused), [Kind::Reply], "refusal");
    let ran = core.handle(prefix_invite("Steve", &[OFFICER_ROLE]), now);
    assert_eq!(kinds(&ran), [], "run");
    sends_over_time(&mut core, ran, now);
    let answered = core.handle(line(INVITED), now);
    assert_eq!(kinds(&answered), [Kind::Reply], "outcome");

    let (mut core, now) = ready_core();
    let waited = core.handle(prefix_invite("steve", &[OFFICER_ROLE]), now);
    assert_eq!(kinds(&waited), [], "wait for Mojang");
    let refused = core.handle(no_player("steve"), now);
    assert_eq!(kinds(&refused), [Kind::Reply], "refusal after the wait");
}

#[test]
fn a_name_check_replaces_its_question_except_for_a_wrong_name() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    let confirmed = core.handle(press("confirm:600", "b1"), now);
    assert_eq!(kinds(&confirmed), [Kind::Form], "name check");
    let wrong = core.handle(submit("Alex"), now);
    assert_eq!(kinds(&wrong), [Kind::Private], "wrong name");
    let ran = core.handle(submit("steve"), now);
    assert_eq!(kinds(&ran), [Kind::Update], "run");
    let answered = after_the_wait(&mut core, line(KICKED), now);
    assert_eq!(kinds(&answered), [Kind::Edit], "outcome");

    let (mut core, now) = ranked_core_with((with_approval(), ranked_kept()));
    core.handle(officer_slash("kick", &["Steve", "spam"], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    let waits = core.handle(submit("Steve"), now);
    assert_eq!(kinds(&waits), [Kind::Update], "approval request");
}

#[test]
fn an_approval_replaces_the_request_and_edits_it_with_the_outcome() {
    let (mut core, now) = ranked_core_with((with_approval(), ranked_kept()));
    let asked = core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    posted_request(&mut core, &asked, now);
    let approve = press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b9");
    let ran = core.handle(approve, now);
    assert_eq!(kinds(&ran), [Kind::Request], "run");
    let answered = core.handle(line(DEMOTED), now);
    assert_eq!(kinds(&answered), [Kind::Request], "outcome");
}

#[test]
fn the_member_card_shows_each_answer_as_its_line() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    let asked = officer_submits(&mut core, "kick", &["spam"], later);
    let question = "**Reason** · spam";
    assert_eq!(kinds(&asked), [Kind::Card(question.into())], "question");

    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    let ran = officer_presses(&mut core, "unmute", later);
    // The card has no line while the action runs, so the ban line is the last.
    assert_eq!(kinds(&ran), [Kind::Card("Not banned".into())], "run");
    let answered = core.handle(line(UNMUTED), later + Duration::from_secs(2));
    let outcome = "Hybridge unmuted **[VIP] Steve**.".to_string();
    assert_eq!(kinds(&answered), [Kind::Card(outcome)], "outcome");

    let (mut core, now) = ranked_core_with((with_approval(), ranked_kept()));
    let later = steve_picked(&mut core, now);
    let waits = officer_presses(&mut core, "demote", later);
    let request = "⏳\u{2002}Another officer must approve this. The request is in <#43>.";
    assert_eq!(
        kinds(&waits),
        [Kind::Card(request.into())],
        "approval request"
    );

    let (mut core, now) = ranked_core_with(ranked_kept());
    let later = steve_picked(&mut core, now);
    let refused = officer_submits(&mut core, "mute", &["45 days"], later);
    let refusal = "❌\u{2002}Hypixel mutes for 30 days at most. Write a shorter duration.";
    assert_eq!(kinds(&refused), [Kind::Card(refusal.into())], "refusal");
}
