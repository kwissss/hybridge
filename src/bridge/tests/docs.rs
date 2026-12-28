use std::collections::BTreeSet;
use std::io::ErrorKind;

use crate::bridge::all_commands;
use crate::config::resolve;

const COMMANDS: &str = include_str!("../../../docs/commands.md");
const CONFIGURATION: &str = include_str!("../../../docs/configuration.md");

fn table_rows(page: &'static str, first_heading: &str) -> Vec<&'static str> {
    let heading = format!("| {first_heading} ");
    page.lines()
        .skip_while(|line| !line.starts_with(&heading))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .collect()
}

#[test]
fn the_docs_list_exactly_the_commands_that_exist() {
    let listed: BTreeSet<&str> = table_rows(COMMANDS, "Command")
        .into_iter()
        .filter_map(|row| row.split(" | ").next())
        .flat_map(|cell| cell.split('`').skip(1).step_by(2))
        .filter_map(|usage| usage.trim_start_matches(['/', '!']).split(' ').next())
        .collect();
    // The floors have the names of the prefix, and the docs give the first and the last floor of each
    // kind, as !help does.
    let exist: BTreeSet<&str> = all_commands()
        .map(|definition| definition.name)
        .filter(|name| *name != "floor")
        .chain(["config", "f1", "f7", "m1", "m7"])
        .collect();
    assert_eq!(listed, exist);
}

#[test]
fn the_docs_list_exactly_the_settings_that_exist_with_their_variables() {
    let listed: BTreeSet<(String, String)> = table_rows(CONFIGURATION, "Setting")
        .into_iter()
        .filter_map(|row| {
            let mut names = row.split('`').skip(1).step_by(2);
            Some((names.next()?.to_owned(), names.next()?.to_owned()))
        })
        .collect();
    let token = ("HYBRIDGE__DISCORD__TOKEN".into(), "token".into());
    let config = resolve([token], &[], |_| Err(ErrorKind::NotFound.into())).unwrap();
    let exist: BTreeSet<(String, String)> = config
        .rows()
        .into_iter()
        .map(|(name, _, _)| name)
        // docs/operations.md has these in a table of their own, by their variables.
        .filter(|name| !name.starts_with("otel."))
        .map(|name| {
            let variable = name.replace('.', "__").to_uppercase();
            (name, format!("HYBRIDGE__{variable}"))
        })
        .collect();
    assert_eq!(listed, exist);
}
