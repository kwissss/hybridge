// What Link my account on the link message does.
use super::accounts::code_of;
use super::player_links::{link, mojang, press};
use super::*;

const LINK: &str = "link-message:link";

#[test]
fn without_a_key_link_my_account_gives_a_code_at_once() {
    let (mut core, now) = ready_core_with(settings().with_lookups(false));
    let given = core.handle(press(LINK, 7), now);
    let code = code_of(&given);
    let text = format!(
        "Type `!link {code}` in guild chat within 10 minutes to link your Minecraft account."
    );
    assert_eq!(
        given,
        [Action::Respond {
            interaction: interaction("b1"),
            response: Response::PrivateCard(answer("Link", &text, YELLOW)),
        }]
    );
    let typed = format!("Guild > [VIP] Steve [Member]: !link {code}");
    let mut linked = core.handle(line(&typed), now);
    linked.extend(core.handle(mojang("Steve"), now));
    let saved = Action::Save(Part::Links(vec![link(7, "Steve")]));
    assert!(linked.contains(&saved), "{linked:?}");
}
