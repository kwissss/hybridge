use std::collections::HashMap;

use twilight_model::application::command::Command;
use twilight_model::guild::Permissions;

use super::slash_commands::{commands, same_commands};

// captured: five commands of the bridge as Discord lists them, with replaced IDs. The length of the
// player of /kick is the one of now.
const LISTED: &str = include_str!("../bridge/tests/fixtures/discord_commands.json");

fn listed() -> Vec<Command> {
    serde_json::from_str(LISTED).expect("the commands are readable")
}

fn ours() -> Vec<Command> {
    let listed = listed();
    let ours: Vec<_> = commands(false)
        .into_iter()
        .filter(|command| listed.iter().any(|other| other.name == command.name))
        .collect();
    assert_eq!(ours.len(), 5);
    ours
}

fn named<'a>(commands: &'a mut [Command], name: &str) -> &'a mut Command {
    (commands.iter_mut())
        .find(|command| command.name == name)
        .expect("the command is listed")
}

#[test]
fn commands_without_a_change_are_the_same_in_any_order() {
    let mut listed = listed();
    assert!(same_commands(&ours(), &listed));
    listed.reverse();
    assert!(same_commands(&ours(), &listed), "another order");
    assert!(same_commands(&[], &[]), "no commands");
}

#[test]
fn each_change_of_a_command_counts() {
    type Change = fn(&mut Vec<Command>);
    let changes: [(&str, Change); 11] = [
        ("a missing command", |commands| {
            commands.pop();
        }),
        ("an extra command", |commands| {
            let mut extra = commands[0].clone();
            extra.name = "extra".into();
            commands.push(extra);
        }),
        ("no commands", Vec::clear),
        ("a description", |commands| {
            named(commands, "list").description = "Old".into();
        }),
        ("a localization", |commands| {
            let german = HashMap::from([("de".into(), "Mitglieder".into())]);
            named(commands, "list").description_localizations = Some(german);
        }),
        ("the permissions", |commands| {
            named(commands, "list").default_member_permissions = Some(Permissions::MANAGE_GUILD);
        }),
        ("a missing option", |commands| {
            named(commands, "kick").options.pop();
        }),
        ("the order of the options", |commands| {
            named(commands, "kick").options.reverse();
        }),
        ("an option that was optional", |commands| {
            named(commands, "dice").options[0].required = Some(true);
        }),
        ("an option without suggestions", |commands| {
            named(commands, "kick").options[0].autocomplete = None;
        }),
        ("the order of the choices", |commands| {
            let choices = &mut named(commands, "dice").options[0].choices;
            choices.as_mut().expect("the kinds of dice").reverse();
        }),
    ];
    for (case, change) in changes {
        let mut listed = listed();
        change(&mut listed);
        assert!(!same_commands(&ours(), &listed), "{case}");
    }
}
