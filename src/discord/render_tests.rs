use twilight_model::channel::message::component::{ButtonStyle, Component};

use super::card;
use super::panel_components::components;
use super::post::allowed_mentions;
use crate::bridge::tests::render_samples;
use crate::bridge::{Button, ButtonKind, Card, CardHead, Panel, component_count};
use crate::heads::Head;

// Discord's limits for a message with layout components, from its component reference.
const COMPONENTS: usize = 40;
const TEXT: usize = 4000;
// twilight refuses a post with a longer text component.
const TEXT_IN_A_COMPONENT: usize = 2000;
const CUSTOM_ID: usize = 100;
const URL: usize = 512;
const BUTTON_LABEL: usize = 80;
const BUTTONS_IN_A_ROW: usize = 5;
const MENU_OPTIONS: usize = 25;
const PLACEHOLDER: usize = 150;
const OPTION_TEXT: usize = 100;
const TEXTS_IN_A_SECTION: usize = 3;

fn snapshot(name: &str, components: &[Component]) {
    insta::assert_json_snapshot!(name, components);
}

// The head as the adapter has it once the cached file of the player's head is read.
fn drawn(card: &Card) -> Vec<Component> {
    let head = match &card.head {
        Some(CardHead::Thumbnail(_)) => Head::File(Vec::new()),
        Some(CardHead::Picture(url)) => Head::Url(url.clone()),
        None => Head::Missing,
    };
    card::components(card, &head, true)
}

// Every component counts toward Discord's limit, also one inside a container or a section.
fn count(components: &[Component]) -> usize {
    components
        .iter()
        .map(|component| {
            1 + match component {
                Component::Container(container) => count(&container.components),
                Component::Section(section) => {
                    count(&section.components) + count(std::slice::from_ref(&section.accessory))
                }
                Component::ActionRow(row) => count(&row.components),
                _ => 0,
            }
        })
        .sum()
}

fn text_length(components: &[Component]) -> usize {
    components
        .iter()
        .map(|component| match component {
            Component::Container(container) => text_length(&container.components),
            Component::Section(section) => text_length(&section.components),
            Component::TextDisplay(text) => text.content.chars().count(),
            _ => 0,
        })
        .sum()
}

fn check_texts(components: &[Component]) {
    for component in components {
        match component {
            Component::Container(container) => check_texts(&container.components),
            Component::Section(section) => check_texts(&section.components),
            Component::TextDisplay(text) => {
                let length = text.content.chars().count();
                assert!((1..=TEXT_IN_A_COMPONENT).contains(&length), "{length}");
            }
            _ => {}
        }
    }
}

fn check_custom_id(id: &str) {
    let length = id.chars().count();
    assert!((1..=CUSTOM_ID).contains(&length), "custom_id {id:?}");
}

fn check_controls(components: &[Component]) {
    for component in components {
        match component {
            Component::Container(container) => check_controls(&container.components),
            Component::Section(section) => {
                let texts = section.components.len();
                assert!((1..=TEXTS_IN_A_SECTION).contains(&texts), "{section:?}");
                check_controls(std::slice::from_ref(&section.accessory));
            }
            Component::ActionRow(row) => {
                let menus = row
                    .components
                    .iter()
                    .filter(|inner| matches!(inner, Component::SelectMenu(_)))
                    .count();
                let fits = match menus {
                    0 => row.components.len() <= BUTTONS_IN_A_ROW,
                    _ => row.components.len() == 1,
                };
                assert!(fits, "{row:?}");
                check_controls(&row.components);
            }
            Component::Button(button) => {
                match &button.url {
                    Some(url) => assert!(url.chars().count() <= URL, "{url:?}"),
                    None => check_custom_id(button.custom_id.as_deref().unwrap_or_default()),
                }
                let label = button.label.as_deref().unwrap_or_default();
                assert!(label.chars().count() <= BUTTON_LABEL, "label {label:?}");
            }
            Component::SelectMenu(menu) => {
                check_custom_id(&menu.custom_id);
                let placeholder = menu.placeholder.as_deref().unwrap_or_default();
                assert!(
                    placeholder.chars().count() <= PLACEHOLDER,
                    "{placeholder:?}"
                );
                let options = menu.options.as_deref().unwrap_or_default();
                assert!(options.len() <= MENU_OPTIONS, "{menu:?}");
                for option in options {
                    assert!(option.label.chars().count() <= OPTION_TEXT, "{option:?}");
                    assert!(option.value.chars().count() <= OPTION_TEXT, "{option:?}");
                }
            }
            _ => {}
        }
    }
}

fn check_limits(components: &[Component]) {
    assert!(count(components) <= COMPONENTS, "{}", count(components));
    assert!(
        text_length(components) <= TEXT,
        "{}",
        text_length(components)
    );
    check_texts(components);
    check_controls(components);
}

// The core holds a page to the limit with its own count, so that count must match the drawing.
fn check_panel(name: &str, panel: &Panel) {
    let drawn = components(panel);
    check_limits(&drawn);
    assert_eq!(component_count(panel), count(&drawn), "{name}");
    snapshot(name, &drawn);
}

fn check_card(name: &str, card: &Card) {
    let drawn = drawn(card);
    check_limits(&drawn);
    snapshot(name, &drawn);
}

#[test]
fn the_setup_checklist_shows_its_marks_and_the_channel_menu() {
    check_panel("setup_checklist", &render_samples::setup_checklist());
}

#[test]
fn a_member_card_shows_grey_buttons_and_the_reasons_under_them() {
    check_panel(
        "member_card_grey_buttons",
        &render_samples::member_card_with_grey_buttons(),
    );
}

#[test]
fn a_long_list_shows_its_first_page_and_the_paging_buttons() {
    check_panel("paged_member_list", &render_samples::paged_member_list());
}

#[test]
fn a_full_page_of_the_purge_list_shows_the_menu_with_the_spared_members_picked() {
    check_panel("purge_review", &render_samples::purge_review());
}

#[test]
fn the_nickname_preview_shows_its_list_and_the_rename_button() {
    check_panel("nickname_preview", &render_samples::nickname_preview());
}

#[test]
fn the_link_members_page_shows_its_suggestions_menu_and_buttons() {
    check_panel("link_members_page", &render_samples::link_members_page());
}

#[test]
fn a_review_card_shows_the_player_and_the_suggested_member_with_pictures() {
    check_panel("link_review_card", &render_samples::link_review_card());
}

#[test]
fn a_confirmation_shows_its_question_and_buttons() {
    check_card(
        "logout_confirmation",
        &render_samples::logout_confirmation(),
    );
}

#[test]
fn a_list_near_the_text_limit_stays_within_it() {
    check_card("long_member_list", &render_samples::long_member_list());
}

#[test]
fn a_result_shows_the_podium_the_next_places_and_the_button_for_the_rest() {
    let card = render_samples::full_competition_result();
    check_card("full_competition_result", &card);
}

#[test]
fn the_full_standings_show_a_page_with_the_paging_buttons() {
    check_card(
        "full_standings_page",
        &render_samples::full_standings_page(),
    );
}

// The last edit of a card turns off what the bridge would answer, and a link needs no answer.
#[test]
fn a_link_button_stays_on_when_the_other_buttons_go_off() {
    let button = |id: &str, kind| Button {
        id: id.into(),
        label: "Test",
        kind,
        emoji: None,
        disabled: false,
    };
    let buttons = vec![
        button("grey", ButtonKind::Grey),
        button("green", ButtonKind::Green),
        button("red", ButtonKind::Red),
        button("https://example.org", ButtonKind::Link),
    ];
    let card = Card::new(0, None, vec!["Text".into()], buttons);
    let drawn = |enabled| {
        let components = card::components(&card, &Head::Missing, enabled);
        check_limits(&components);
        let [Component::Container(container)] = &components[..] else {
            panic!("{components:?}");
        };
        let Some(Component::ActionRow(row)) = container.components.last() else {
            panic!("{container:?}");
        };
        let buttons = row.components.iter().map(|part| match part {
            Component::Button(button) => {
                let goes_to = button.url.clone().or(button.custom_id.clone());
                (button.style, goes_to.unwrap(), button.disabled)
            }
            other => panic!("{other:?}"),
        });
        buttons.collect::<Vec<_>>()
    };
    for enabled in [true, false] {
        let expected = [
            (ButtonStyle::Secondary, "grey".to_string(), !enabled),
            (ButtonStyle::Success, "green".into(), !enabled),
            (ButtonStyle::Danger, "red".into(), !enabled),
            (ButtonStyle::Link, "https://example.org".into(), false),
        ];
        assert_eq!(drawn(enabled), expected);
    }
}

// The rows of a long section go out in several texts, and no row is cut or lost.
#[test]
fn a_long_section_keeps_each_row_whole() {
    let rows: Vec<String> = (1..=125)
        .map(|n| format!("#{n} TestPlayer{n} · 12.5"))
        .collect();
    let card = Card::new(0, None, vec![rows.join("\n")], Vec::new());
    let drawn = drawn(&card);
    check_limits(&drawn);
    let [Component::Container(container)] = &drawn[..] else {
        panic!("{drawn:?}");
    };
    let texts = container.components.iter().filter_map(|part| match part {
        Component::TextDisplay(text) => Some(text.content.as_str()),
        _ => None,
    });
    let shown = texts.collect::<Vec<_>>().join("\n");
    assert_eq!(shown, card.sections.join("\n"));
}

// A cut would leave each half with one fence of the block.
#[test]
fn a_long_code_block_stays_whole() {
    let block = format!("```\n{}```", "TestPlayer_0001 ●\n".repeat(200));
    let card = Card::new(0, None, vec![block.clone()], Vec::new());
    let [Component::Container(container)] = &drawn(&card)[..] else {
        panic!("one container");
    };
    let [Component::TextDisplay(text)] = &container.components[..] else {
        panic!("{:?}", container.components);
    };
    assert_eq!(text.content, block);
}

fn texts_of(card: &Card) -> Vec<String> {
    let drawn = drawn(card);
    check_limits(&drawn);
    let [Component::Container(container)] = &drawn[..] else {
        panic!("one container: {drawn:?}");
    };
    (container.components.iter())
        .filter_map(|part| match part {
            Component::TextDisplay(text) => Some(text.content.clone()),
            _ => None,
        })
        .collect()
}

// A cut comes after a block, and the label of a block stays with it.
#[test]
fn a_long_text_with_code_blocks_is_cut_between_them() {
    let block = |label: &str| format!("**{label}**\n```\n{}```", "A line of the MOTD\n".repeat(60));
    let (before, after) = (block("Before"), block("After"));
    let facts = format!("{before}\n{after}\n**By** · <@7>");
    let card = Card::new(0, None, vec![facts], Vec::new());
    assert_eq!(texts_of(&card), [before, format!("{after}\n**By** · <@7>")]);
}

#[test]
fn an_entry_with_the_longest_motd_fits_and_closes_each_code_block() {
    for fill in ["a", "`", "_"] {
        let texts = texts_of(&render_samples::longest_motd_entry(fill));
        for text in &texts {
            assert_eq!(text.matches("```").count() % 2, 0, "{text}");
        }
        let entry = texts.join("\n");
        for part in [
            "**Before**\n```\n1. Old1",
            "**After**\n```\n1. New1",
            "**By** · <@7>\n**Reason** · The",
        ] {
            assert!(entry.contains(part), "{part}: {entry}");
        }
        assert_eq!(entry.matches("```").count(), 4, "{entry}");
        assert_eq!(entry.matches("…\n```").count(), 2, "{entry}");
    }
}

#[test]
fn an_entry_with_the_longest_setting_fits() {
    let entry = texts_of(&render_samples::longest_setting_entry()).join("\n");
    assert_eq!(entry.matches("<@&").count(), 50, "{entry}");
}

#[test]
fn the_top_of_the_week_shows_its_list_and_the_age_of_the_data() {
    check_card("top_week", &render_samples::top_week());
}

#[test]
fn a_join_request_shows_the_head_beside_its_first_section() {
    check_card("join_request", &render_samples::join_request());
}

// With an empty "parse", Discord pings only the listed users and roles, whatever the text holds.
#[test]
fn a_post_allows_only_its_named_members_and_the_role_of_an_alert_to_be_pinged() {
    let member = |id| std::num::NonZeroU64::new(id).unwrap();
    let cases = [
        (vec![], None, serde_json::json!({ "parse": [] })),
        (
            vec![member(9), member(8)],
            None,
            serde_json::json!({ "parse": [], "users": ["9", "8"] }),
        ),
        (
            vec![],
            Some(member(44)),
            serde_json::json!({ "parse": [], "roles": ["44"] }),
        ),
    ];
    for (pings, role, expected) in cases {
        let mentions = serde_json::to_value(allowed_mentions(&pings, role)).unwrap();
        assert_eq!(mentions, expected);
    }
}

#[test]
fn an_expired_join_request_shows_the_invite_button() {
    check_card(
        "expired_join_request",
        &render_samples::expired_join_request(),
    );
}

#[test]
fn a_denied_join_request_keeps_only_the_link() {
    check_card(
        "denied_join_request",
        &render_samples::denied_join_request(),
    );
}

#[test]
fn an_invitation_shows_the_inviters_head_and_a_green_accept_below_a_divider() {
    check_card("invitation", &render_samples::invitation());
}

#[test]
fn an_expired_invitation_has_no_button() {
    check_card("expired_invitation", &render_samples::expired_invitation());
}

#[test]
fn the_next_rank_marks_each_met_condition() {
    check_card("next_rank", &render_samples::next_rank());
}

// The small text below the last divider of the offer is enough above its buttons.
#[test]
fn the_dm_of_an_offer_keeps_only_the_link_once_it_expired() {
    let (offer, expired) = render_samples::offer_dms();
    check_card("offer_dm", &offer);
    let Some(CardHead::Picture(icon)) = &expired.head else {
        panic!("{expired:?}");
    };
    // The last edit of a card turns its buttons off.
    let drawn = card::components(&expired, &Head::Url(icon.clone()), false);
    check_limits(&drawn);
    snapshot("expired_offer_dm", &drawn);
}

#[test]
fn small_text_below_a_divider_needs_no_second_divider_above_the_buttons() {
    let button = || Button {
        id: "test".into(),
        label: "Test",
        kind: ButtonKind::Grey,
        emoji: None,
        disabled: false,
    };
    let text = |text: &str| text.to_string();
    let cases = [
        ("small text", vec!["Text", "-# Small"], false, false),
        (
            "two small lines",
            vec!["Text", "-# One\n-# Two"],
            false,
            false,
        ),
        ("normal text", vec!["Text", "More"], false, true),
        (
            "normal and small text",
            vec!["Text", "More\n-# Small"],
            false,
            true,
        ),
        ("small text alone", vec!["-# Small"], false, true),
        (
            "small text above normal text",
            vec!["-# Small", "Text"],
            false,
            true,
        ),
        (
            "no divider above small text",
            vec!["Text", "-# Small"],
            true,
            true,
        ),
    ];
    for (name, sections, spaced, divided) in cases {
        let sections = sections.into_iter().map(text).collect();
        let mut card = Card::new(0, None, sections, vec![button()]);
        card.spaced = spaced;
        let drawn = drawn(&card);
        let [Component::Container(container)] = &drawn[..] else {
            panic!("{drawn:?}");
        };
        let [.., above, Component::ActionRow(_)] = &container.components[..] else {
            panic!("{container:?}");
        };
        let separator = matches!(above, Component::Separator(_));
        assert_eq!(separator, divided, "{name}");
    }
}

#[test]
fn a_card_can_leave_out_the_divider_above_its_buttons() {
    let mut card = render_samples::logout_confirmation();
    for (undivided_buttons, dividers) in [(false, 1), (true, 0)] {
        card.undivided_buttons = undivided_buttons;
        let [Component::Container(container)] = &drawn(&card)[..] else {
            panic!("one container");
        };
        let shown = container.components.iter();
        let count = shown.filter(|part| matches!(part, Component::Separator(_)));
        assert_eq!(count.count(), dividers, "{undivided_buttons}");
    }
}

// Only a message with a heading has a divider above its buttons.
#[test]
fn a_notice_by_dm_shows_the_icon_and_the_link_button_also_after_a_press() {
    let [notice, kept, denied] = render_samples::notice_dms();
    for (name, card) in [
        ("link_notice_dm", notice),
        ("kept_link_dm", kept),
        ("denied_request_dm", denied),
    ] {
        check_card(name, &card);
    }
}

#[test]
fn the_cards_about_an_inactivity_notice_have_a_divider_above_their_small_text() {
    let [ended, set, post] = render_samples::inactivity_cards();
    for (name, card) in [
        ("inactivity_ended_dm", ended),
        ("inactivity_set_answer", set),
        ("inactivity_set_post", post),
    ] {
        check_card(name, &card);
    }
}

#[test]
fn the_daily_rank_check_shows_its_lists_apart_and_the_button_in_each_direct_message() {
    let [notice, warned, demoted] = render_samples::rank_check();
    for (name, card) in [
        ("rank_check", notice),
        ("rank_warning_dm", warned),
        ("rank_loss_dm", demoted),
    ] {
        check_card(name, &card);
    }
}
