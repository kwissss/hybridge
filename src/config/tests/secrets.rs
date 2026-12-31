// The secrets, as a variable or a file gives them. No assertion prints the text of a secret.
use super::*;

const VARIABLES: [&str; 3] = [
    "HYBRIDGE__DISCORD__TOKEN",
    "HYBRIDGE__HYPIXEL__API_KEY",
    "HYBRIDGE__HYPIXEL__GUILD_KEY",
];
const PATH: &str = "/run/secrets/key";
const EXPECTED: &str =
    "a string that is not empty and has no line break or other control character";

// The configuration with this text in the variable and in its file, each with its source.
fn from_both(var: &str, text: &str) -> [(Source, Result<Config, Vec<ConfigError>>); 2] {
    let file_var = format!("{var}_FILE");
    let others = || {
        let token = (var != TOKEN.0).then_some(TOKEN);
        token.into_iter().chain([CHANNEL])
    };
    let from_variable: Vec<_> = others().chain([(var, text)]).collect();
    let from_file: Vec<_> = others().chain([(file_var.as_str(), PATH)]).collect();
    [
        (env_source(var), run(&from_variable, &[])),
        (
            Source::SecretFile {
                var: file_var.clone(),
                path: PATH.into(),
            },
            run(&from_file, &[(PATH, text)]),
        ),
    ]
}

fn secret<'a>(config: &'a Config, var: &str) -> Option<&'a Secret> {
    match var {
        "HYBRIDGE__DISCORD__TOKEN" => Some(&config.discord.token.value),
        "HYBRIDGE__HYPIXEL__API_KEY" => config.hypixel.api_key.value.as_ref(),
        _ => config.hypixel.guild_key.value.as_ref(),
    }
}

#[test]
fn a_secret_loses_the_white_space_at_its_ends() {
    for var in VARIABLES {
        for (name, text) in [
            ("none", "k3y-value"),
            ("a line break", "k3y-value\n"),
            ("a Windows line break", "k3y-value\r\n"),
            ("two line breaks", "k3y-value\n\n"),
            ("a space before a line break", "k3y-value \n"),
            ("white space at both ends", " \t\nk3y-value\t "),
        ] {
            for (source, config) in from_both(var, text) {
                let config = config.unwrap_or_else(|e| panic!("{source}, {name}: {e:?}"));
                let value = secret(&config, var).map(Secret::expose);
                assert!(value == Some("k3y-value"), "{source}, {name}");
            }
        }
    }
}

#[test]
fn a_secret_that_no_request_can_carry_stops_the_start_without_its_value() {
    for var in VARIABLES {
        for (name, text) in [
            ("a line break in the middle", "k3y\nvalue"),
            ("a Windows line break in the middle", "k3y\r\nvalue"),
            ("a tab in the middle", "k3y\tvalue"),
            ("a zero byte at the end", "k3y-value\0"),
            ("nothing", ""),
            ("only white space", " \t\r\n "),
        ] {
            for (source, config) in from_both(var, text) {
                let Err(errors) = config else {
                    panic!("{source}, {name}: the start goes on");
                };
                let shown: Vec<String> = errors.iter().map(ToString::to_string).collect();
                let hidden = !format!("{errors:?} {shown:?}").contains("k3y");
                assert!(hidden, "{source}, {name}: the error shows the value");
                assert_eq!(shown, [format!("{source} must be {EXPECTED}")], "{name}");
            }
        }
    }
}
