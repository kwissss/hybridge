use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::accounts::{Link, LinkFinding};
use super::cards::{YELLOW, unix};
use super::commands;
use super::directory::{Missing, Player, Unknown};
use super::discord_text::OutsideText;
use super::head_emojis::HEAD_GAP;
use super::link_codes::CodeWanted;
use super::linked_sign_ups::SignUpPlace;
use super::lookups::ONLY_MEMBERS;
use super::member_list::Membership;
use super::questions::{Question, Read};
use super::refusals::HOURGLASS;
use super::typed_uuids::UuidCommand;
use super::{
    Action, Button, ButtonKind, Caller, Card, Cause, CommandAnswer, Core, PlayerUuid, Press,
    Requester,
};

// A player who sets the Discord name on Hypixel after a failed /link can try again this long after
// the last request.
const LINK_RETRY: Duration = Duration::from_secs(5 * 60);

const AGAIN: &str = "link-again:";

// A link through the Hypixel profile.
pub(super) struct ProfileLink {
    member: NonZeroU64,
    // The profile must name this Discord username.
    username: String,
    requester: Requester,
    fallback: Fallback,
}

// What the member gets when the profile cannot link them. A name without a player gives only the
// reason in each case. When the profile names the member but the player is linked to somebody else,
// `profile_link_taken` decides instead.
#[derive(Clone, Copy)]
pub(super) enum Fallback {
    Reason,
    // With the sign-up that the link finishes, also one by the code.
    ReasonAndCode(Option<SignUpPlace>),
}

impl Fallback {
    fn sign_up(self) -> Option<SignUpPlace> {
        match self {
            Fallback::Reason => None,
            Fallback::ReasonAndCode(sign_up) => sign_up,
        }
    }
}

// The button has all that another try needs, so it works after a restart.
pub(super) fn again_button(id: &str) -> Option<(Fallback, PlayerUuid)> {
    let mut parts = id.strip_prefix(AGAIN)?.splitn(3, ':');
    let (fallback, uuid, place) = (parts.next()?, parts.next()?, parts.next());
    let fallback = match (fallback, place) {
        ("reason", None) => Fallback::Reason,
        ("code", None) => Fallback::ReasonAndCode(None),
        ("code", Some(place)) => Fallback::ReasonAndCode(Some(SignUpPlace::parse(place)?)),
        _ => return None,
    };
    Some((fallback, PlayerUuid::parse(uuid)?))
}

fn try_again(fallback: Fallback, uuid: PlayerUuid) -> Button {
    Button {
        id: match fallback {
            Fallback::Reason => format!("{AGAIN}reason:{uuid}"),
            Fallback::ReasonAndCode(None) => format!("{AGAIN}code:{uuid}"),
            Fallback::ReasonAndCode(Some(place)) => format!("{AGAIN}code:{uuid}:{place}"),
        },
        label: "Try again",
        kind: ButtonKind::Grey,
        emoji: None,
        disabled: false,
    }
}

// Whose Discord name the profile has, when it is not the member's.
enum Names {
    None,
    Another,
}

impl Names {
    fn text(&self) -> &'static str {
        match self {
            Names::None => "names no Discord account",
            Names::Another => "names another Discord account",
        }
    }

    fn advice(&self) -> &'static str {
        match self {
            Names::None => {
                "Open your profile menu in the game, and add your Discord name under Social Media. Then press Try again."
            }
            Names::Another => {
                "Change your Discord name in the profile menu in the game, under Social Media. Then press Try again."
            }
        }
    }
}

impl ProfileLink {
    fn cause(&self) -> Cause {
        Cause::command(&commands::link::LINK, &Caller::Discord(self.member))
    }
}

impl Core {
    // Linking through the Hypixel profile reads the Discord name that the player set there.
    pub(super) fn start_profile_link(
        &mut self,
        member: NonZeroU64,
        username: &str,
        player: String,
        requester: Requester,
        fallback: Fallback,
        now: Instant,
    ) -> Vec<Action> {
        let passed = self.pass_link_gate(member, username, requester, fallback, now);
        let (wait, link) = match passed {
            Ok(passed) => passed,
            Err(refused) => return refused,
        };
        let mut actions: Vec<Action> = wait.into_iter().collect();
        self.links.finding.push(&player, LinkFinding::Profile(link));
        actions.extend(self.find_uuid(&player, now));
        actions
    }

    // The same for the player of the button. Another member can see the message, so the button acts
    // for whoever presses it.
    pub(super) fn link_again_pressed(
        &mut self,
        press: Press,
        fallback: Fallback,
        uuid: PlayerUuid,
        now: Instant,
    ) -> Vec<Action> {
        let requester = Requester::press(press.interaction);
        let passed = self.pass_link_gate(press.user, &press.username, requester, fallback, now);
        let (wait, link) = match passed {
            Ok(passed) => passed,
            Err(refused) => return refused,
        };
        let mut actions: Vec<Action> = wait.into_iter().collect();
        actions.extend(match self.player_with(uuid) {
            Some(player) => self.profile_link_found(link, Ok(player), now),
            None => self.wait_for_name(uuid, UuidCommand::Link(link), now),
        });
        actions
    }

    fn way_to_code(&self, member: NonZeroU64) -> &'static str {
        match self.links.of_discord(member) {
            Some(_) => "`/link` without a name and press Link another account",
            None => "`/link` without a name",
        }
    }

    fn pass_link_gate(
        &mut self,
        member: NonZeroU64,
        username: &str,
        requester: Requester,
        fallback: Fallback,
        now: Instant,
    ) -> Result<(Option<Action>, ProfileLink), Vec<Action>> {
        if !self.settings.lookups() {
            let text = format!(
                "Linking by Hypixel profile needs a Hypixel key. Run {} to get a code instead.",
                self.way_to_code(member)
            );
            return Err(self.profile_link_failed(requester, self.refusal(text)));
        }
        // A failed read is not kept, so without this each try in an outage sends a request. A code
        // needs no read and starts no cooldown.
        let caller = Caller::Discord(member);
        if let Some(refusal) = self.start_use(&commands::link::LINK, &caller, &requester, now) {
            return Err(refusal);
        }
        let (wait, requester) = requester.waits(true);
        let link = ProfileLink {
            member,
            username: username.to_string(),
            requester,
            fallback,
        };
        Ok((wait, link))
    }

    pub(super) fn profile_link_found(
        &mut self,
        link: ProfileLink,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        match found {
            Ok(Player { uuid, name }) => {
                let cause = link.cause();
                self.links
                    .asking
                    .push(uuid, (link, name.plain().to_string()));
                self.ask_hypixel(Question::DiscordName(uuid), cause, now)
            }
            Err(unknown) => {
                let text = unknown.text().to_string();
                match unknown.missing {
                    Missing::Unavailable | Missing::Limited(_) => {
                        self.profile_link_unread(link, &text, now)
                    }
                    // Another try with the right name can still link.
                    Missing::Invalid | Missing::NoPlayer => {
                        self.profile_link_failed(link.requester, self.refusal(text))
                    }
                }
            }
        }
    }

    // The UUID is the one that the Hypixel profile was fetched by.
    pub(super) fn profile_link_answered(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<String>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let question = Question::DiscordName(uuid);
        let mut actions = Vec::new();
        for (link, player) in self.links.asking.collect(uuid) {
            let read = match read {
                Ok(read) => read,
                Err(text) => {
                    actions.extend(self.profile_link_unread(link, text, now));
                    continue;
                }
            };
            let names = match &read.found {
                Some(named) if named.eq_ignore_ascii_case(&link.username) => {
                    actions.extend(self.linked_by_profile(link, uuid, &player, now));
                    continue;
                }
                // This is the kept answer, and the new one decides.
                _ if self.lookups.is_asking(&question) => {
                    self.links.asking.push(uuid, (link, player));
                    continue;
                }
                Some(_) => Names::Another,
                None => Names::None,
            };
            let next = self.next_read(uuid, read.at);
            if now >= next {
                // Older times limit nothing.
                (self.links.asked_again).retain(|_, asked| now - *asked < LINK_RETRY);
                self.links.asked_again.insert(uuid, now);
                let cause = link.cause();
                self.links.asking.push(uuid, (link, player));
                actions.extend(self.ask_hypixel_again(question.clone(), cause, now));
                continue;
            }
            let shown = OutsideText::from(&player);
            // Without a read just now, the press or the command came too early.
            let card = if read.at == now {
                let text = format!("**{shown}'s Hypixel profile {}.**", names.text());
                let mut card = self.refusal(text);
                card.sections.push(names.advice().into());
                card
            } else {
                let next = unix(self.wall_time(next));
                let text = format!(
                    "{HOURGLASS}{HEAD_GAP}**Hybridge can read {shown}'s Hypixel profile again <t:{next}:R>.**"
                );
                let last = format!("So far, it {}. {}", names.text(), names.advice());
                let mut sections = vec![text, last];
                // The code needs no read.
                if matches!(link.fallback, Fallback::Reason) {
                    sections.push(format!(
                        "-# Guild members can run {} to link with a code now.",
                        self.way_to_code(link.member)
                    ));
                }
                Card::new(YELLOW, None, sections, Vec::new())
            };
            let card = Card {
                buttons: vec![try_again(link.fallback, uuid)],
                undivided_buttons: true,
                ..card
            };
            actions.extend(self.not_linked_by_profile(link, card, false, now));
        }
        actions
    }

    // The reason, with the code as the way out where the member gets one.
    fn not_linked_by_profile(
        &mut self,
        link: ProfileLink,
        why: Card,
        only_members: bool,
        now: Instant,
    ) -> Vec<Action> {
        let ProfileLink {
            member,
            username,
            requester,
            fallback,
        } = link;
        match fallback {
            Fallback::Reason => self.profile_link_failed(requester, why),
            Fallback::ReasonAndCode(sign_up) => {
                let wanted = CodeWanted {
                    member,
                    username,
                    requester,
                    sign_up,
                };
                self.link_code_after(wanted, Some(why), only_members, now)
            }
        }
    }

    // A limit holds the read back, so the time of the last read stays when the next one may go out.
    pub(super) fn profile_link_limited(
        &mut self,
        uuid: PlayerUuid,
        read: &Result<Read<Option<String>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        self.links.asked_again.remove(&uuid);
        self.profile_link_answered(uuid, read, now)
    }

    // When a failed /link may ask Hypixel again, also after a request that failed.
    fn next_read(&self, uuid: PlayerUuid, read_at: Instant) -> Instant {
        let asked = self.links.asked_again.get(&uuid);
        asked.map_or(read_at, |asked| read_at.max(*asked)) + LINK_RETRY
    }

    fn linked_by_profile(
        &mut self,
        link: ProfileLink,
        uuid: PlayerUuid,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        // The username in the profile can belong to somebody else by now, so only a code or an
        // admin takes the player from another member.
        if (self.link_of_uuid(uuid)).is_some_and(|other| other.discord != link.member) {
            return self.profile_link_taken(link, uuid, player, now);
        }
        let made = Link {
            discord: link.member,
            uuid,
        };
        let (linked, _) = self.make_link(made.clone());
        let sign_up = link.fallback.sign_up();
        let name = OutsideText::from(player);
        let mut actions = self.answer_link(&made, &name, sign_up, link.requester, now);
        actions.extend(linked);
        actions
    }

    fn profile_link_taken(
        &mut self,
        link: ProfileLink,
        uuid: PlayerUuid,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        let taken = format!(
            "{} is already linked to another Discord account.",
            OutsideText::from(player)
        );
        let only_members = match self.membership(uuid) {
            Membership::In => false,
            Membership::Unknown | Membership::MaybeRenamed => true,
            Membership::Outside => {
                let card = self.refusal(format!("{taken} Ask an admin to change it."));
                return self.profile_link_failed(link.requester, card);
            }
        };
        let why = Some(self.refusal(format!("**{taken}**")));
        let wanted = CodeWanted {
            member: link.member,
            username: link.username,
            requester: link.requester,
            sign_up: link.fallback.sign_up(),
        };
        self.link_code_after(wanted, why, only_members, now)
    }

    // Hypixel or Mojang gave no answer, or no key reads the player.
    pub(super) fn profile_link_unread(
        &mut self,
        link: ProfileLink,
        text: &str,
        now: Instant,
    ) -> Vec<Action> {
        // The member list can miss a member who joined a moment ago.
        let only_members = text == ONLY_MEMBERS;
        let why = match link.fallback {
            Fallback::Reason => self.refusal(text),
            Fallback::ReasonAndCode(_) => self.refusal(format!("**{text}**")),
        };
        self.not_linked_by_profile(link, why, only_members, now)
    }

    fn profile_link_failed(&mut self, requester: Requester, card: Card) -> Vec<Action> {
        self.answer(requester, CommandAnswer::on_discord(card).private())
    }
}
