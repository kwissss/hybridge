use std::time::Instant;

use super::commands::fixed_name;
use super::link_message::LinkMessage;
use super::{Action, Core, Event, TraceNote, routes};

impl Core {
    #[cfg(test)]
    pub fn handle(&mut self, event: Event, now: Instant) -> Vec<Action> {
        self.handle_traced(event, now).0
    }

    // The actions, and beside them the trace facts of the event, which change nothing that
    // members see.
    pub fn handle_traced(&mut self, event: Event, now: Instant) -> (Vec<Action>, TraceNote) {
        let stopping = matches!(event, Event::ShuttingDown(_));
        let pressed = routes::pressed(&event);
        let first = self.started.is_none();
        self.send_queue.event(now);
        if first {
            self.start_mutes(now);
            self.start_invites(now);
        }
        self.started.get_or_insert(now);
        // A reaction that comes after the end of a wait must not join it.
        self.end_reaction_waits(now);
        // Old answers of the player directory go before the event can read them.
        self.directory_tick(now);
        let mut actions = Vec::new();
        if first {
            actions.extend(self.forget_unused_names());
            actions.extend(self.start_downtime(now));
        }
        actions.extend(self.fetch_tick(now));
        // A refusal from a day ago goes before the event, such as a panel, can show it.
        actions.extend(self.game_refusals_tick(now));
        // A result of the player history that comes after the end of its wait must do nothing.
        actions.extend(self.gains_tick(now));
        // A join or a name that comes after the end of an invitation must not change its card.
        actions.extend(self.expire_invitations(now));
        // Before the event can change the link or the name.
        self.trace.player = self.linked_player(&event);
        if let Event::SlashCommand(command) = &event {
            self.trace.command = Some(fixed_name(&command.name));
        }
        actions.extend(self.apply(event, now));
        actions.extend(self.answer_during_limits(now));
        // Before the queue sends the next line, because the event can turn the switch off.
        self.drop_reactions_while_off();
        actions.extend(self.place_commands());
        if first {
            actions.extend(self.start_waitlist(now));
            actions.extend(self.start_standing::<LinkMessage>(now));
            actions.extend(self.end_kept_approvals());
        }
        actions.extend(self.connection_tick(now));
        actions.extend(self.in_flight_expired(now));
        actions.extend(self.raw_lines_tick(now));
        actions.extend(self.expired_confirmations(now));
        actions.extend(self.expired_approvals(now));
        actions.extend(self.expire_bans(now));
        actions.extend(self.save_linked_mutes(now));
        if !stopping {
            actions.extend(self.ban_cards_tick(now));
        }
        actions.extend(self.expire_inactivity_notices(now));
        actions.extend(self.join_checks_tick(now));
        actions.extend(self.guild_masters_tick(now));
        actions.extend(self.expire_join_requests(now));
        actions.extend(self.expire_notice_replies(now));
        actions.extend(self.motd_schedule_tick(now));
        actions.extend(self.anniversaries_tick(now));
        if !stopping {
            actions.extend(self.competitions_tick(now));
        }
        actions.extend(self.coleweight_round_tick(now));
        // The stop failed the open read of the member list, so the run would take the old list, and
        // at most one of its lines would go out.
        if !stopping {
            actions.extend(self.auto_ranks_tick(now));
        }
        actions.extend(self.news_tick(now));
        actions.extend(self.unhandled.due(now));

        actions.extend(self.waitlist_tick(now));
        self.note_lost_access();
        if !stopping {
            actions.extend(self.link_message_tick());
            actions.extend(self.join_links_tick(now));
            actions.extend(self.alive_tick(now));
            actions.extend(self.chips_tick(now));
            actions.extend(self.backup_tick(now));
            actions.extend(self.releases_tick(now));
        }
        actions.extend(self.close_idle_panels(now));
        actions.extend(self.name_search_tick(now));
        self.member_list_tick(now);
        self.speak_check_tick(now);
        self.login_language_tick(now);
        actions.extend(self.message_privacy_tick(now));
        self.limbo_tick(now);
        actions.extend(self.recheck_waiting_kick(now));
        actions.extend(self.notifications_tick(now));
        actions.extend(self.send_next(now));
        actions.extend(self.redraw_changed_panels(now));
        // The names that the event looks up in the background wait until now, so they go out
        // together.
        actions.extend(self.fetch_tick(now));
        let actions = self.finish_actions(actions, pressed, stopping, now);
        (actions, std::mem::take(&mut self.trace))
    }
}
