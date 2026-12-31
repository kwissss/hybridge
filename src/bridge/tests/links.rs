use super::*;

// Made with a Java port of UrlFormatter.kt from shrimple-guild/pridge at 480d447.
pub(super) const PRIDGE_VECTORS: [(&str, &str); 5] = [
    ("https://example.com", "bõъфs#юÌãá5GćáU]Aяжzs&CJQ[+9vщἱ"),
    (
        "https://tenor.com/view/cat-dance-gif-12345",
        "xцъMἶч2зchŸÎÙćqHêVCÍьÛyĉ#тòçй#Üòa#7tÕljbxÌ0ÕFTPёqэvyἶz9]",
    ),
    (
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "QÙô1ÜâWÍñŒF?чiõLйÑÜéщἳk+qяôxAHquюèóp{XT]нèйùoфDYúмтÙÌõZ42",
    ),
    (
        "https://cdn.discordapp.com/attachments/1555310394518540460/1444000000000000000/image.png?ex=692b1c3e&is=6929cabe&hm=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef&",
        "щ|8улœrëçяgÎыW+0fἶwцÍёeщqëh]ùыиюHnŒ|zoN-ÎἶйôòжaSюvL9{üãзἲйôÌἰ-ъXJĉнÏQ&ç]RrC25ù=ëзZyv{ÚdTкzäJvûGшõÜ-WLYἴOÌn[v7ÚDéÚK0éÏ=&ZÖ3ушÍдἷуÖ",
    ),
    (
        "https://de.wikipedia.org/wiki/Größe",
        "ÕyÚSNhJAiF1êe4+ûf025u2шÛZhŸἷòDἴ4ἰэ+ÑñqἵDŸ&ÑцLu1ĉ",
    ),
];

#[test]
fn a_link_keeps_its_placeholder_on_a_full_line() {
    let (mut core, now) = ready_core_with(settings().with_link_encoder(LinkEncoder::Placeholder));
    let text = "d".repeat(246);
    let content = format!("{text} https://example.com");
    let actions = core.handle(discord("Alice", &content), now);
    assert_eq!(
        echoed_parts(&mut core, actions, now),
        [
            gc(&format!("Alice: {}➩", "d".repeat(242))),
            gc("➩dddd [link]"),
        ]
    );
}

#[test]
fn links_become_pridge_tokens() {
    for (url, token) in PRIDGE_VECTORS {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", url), now),
            [gc(&format!("Alice: [LINK]({token})"))],
            "{url}"
        );
    }
}

#[test]
fn tracking_parameters_are_removed() {
    let cases = [
        (
            "si",
            "https://youtu.be/dQw4w9WgXcQ?si=Xy12abCD",
            "bÖ3Ì|Rн-kœ7ĉÙмÕvь8PfäPOçчe8эXкYŒьznBngἳыć",
        ),
        (
            "utm parameters around a real one",
            "https://example.com/a?utm_source=x&id=5&utm_medium=y",
            "ÕaòŸä}йцaё]q7D1œjoдἱWйûἰeлuἶмèд+ьÑтVôй",
        ),
        (
            "fbclid before a fragment",
            "https://example.com/a?fbclid=IwAR0#top",
            "QZйюэÖmÛнóἲj[6ἵDWvpцйâдyt|s2ä%qćè{ùÿć",
        ),
        (
            "Discord attachment parameters stay",
            PRIDGE_VECTORS[3].0,
            PRIDGE_VECTORS[3].1,
        ),
    ];
    for (name, url, token) in cases {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", url), now),
            [gc(&format!("Alice: [LINK]({token})"))],
            "{name}"
        );
    }
}

#[test]
fn none_encoder_writes_placeholders_at_the_end() {
    let attachment = |url: &str, content_type: &str| Attachment {
        url: url.into(),
        content_type: Some(content_type.into()),
    };
    let cases = [
        (
            "link in the text",
            "see https://example.com now",
            vec![],
            "Alice: see now [link]",
        ),
        (
            "tenor gif",
            "https://tenor.com/view/cat-dance-gif-12345",
            vec![],
            "Alice: [image]",
        ),
        (
            "image file",
            "https://example.com/cat.PNG?x=1",
            vec![],
            "Alice: [image]",
        ),
        (
            "attachments after the links in the text",
            "here https://example.com",
            vec![
                attachment(
                    "https://cdn.discordapp.com/attachments/1/2/cat",
                    "image/png",
                ),
                attachment(
                    "https://cdn.discordapp.com/attachments/1/3/notes",
                    "application/pdf",
                ),
            ],
            "Alice: here [link] [image] [link]",
        ),
    ];
    for (name, content, attachments, expected) in cases {
        let (mut core, now) =
            connected_core_with(settings().with_link_encoder(LinkEncoder::Placeholder));
        let event = Event::DiscordMessage(Box::new(DiscordMessage {
            attachments,
            ..message(content)
        }));
        assert_eq!(core.handle(event, now), [gc(expected)], "{name}");
    }
}

#[test]
fn links_in_discord_markup_never_go_out_raw() {
    let cases = [
        (
            "link without a preview",
            "<https://example.com> nice",
            "Alice: nice [link]",
        ),
        (
            "masked link",
            "see [my site](https://example.com)",
            "Alice: see [my site] [link]",
        ),
        ("spoiler", "||https://example.com||", "Alice: [link]"),
        (
            "in parentheses",
            "(https://example.com) ok",
            "Alice: ok [link]",
        ),
        (
            "two links in one word",
            "https://a.com|https://b.com",
            "Alice: [link] [link]",
        ),
    ];
    for (name, content, expected) in cases {
        let (mut core, now) =
            connected_core_with(settings().with_link_encoder(LinkEncoder::Placeholder));
        assert_eq!(
            core.handle(discord("Alice", content), now),
            [gc(expected)],
            "{name}"
        );
    }
}

#[test]
fn links_fit_on_the_last_line_or_become_placeholders() {
    let [example, tenor, youtube, discord_image] = [0, 1, 2, 3].map(|i| PRIDGE_VECTORS[i]);
    let a = "a".repeat(200);
    let b = "b".repeat(240);
    let c = "c".repeat(20);
    let x = "x".repeat(187);
    let cases = [
        (
            "one line with the links that fit",
            format!("hi {} {} {}", discord_image.0, youtube.0, tenor.0),
            vec![format!(
                "Alice: hi [LINK]({}) [link] [image]",
                discord_image.1
            )],
        ),
        (
            "a link too long for the line",
            format!("{a} {}", discord_image.0),
            vec![format!("Alice: {a} [image]")],
        ),
        (
            "only text splits",
            format!("{b} {c} {}", example.0),
            vec![
                format!("Alice: {b} ➩"),
                format!("➩{c} [LINK]({})", example.1),
            ],
        ),
        (
            "a link leaves room for the placeholder of the next",
            format!("{x} {} {}", example.0, tenor.0),
            vec![format!("Alice: {x} [link] [image]")],
        ),
    ];
    for (name, content, expected) in cases {
        let (mut core, now) = ready_core();
        let actions = core.handle(discord("Alice", &content), now);
        let expected: Vec<Action> = expected.iter().map(|line| gc(line)).collect();
        assert_eq!(echoed_parts(&mut core, actions, now), expected, "{name}");
    }
}

#[test]
fn links_keep_the_parentheses_of_their_path() {
    let url = "https://en.wikipedia.org/wiki/Rust_(programming_language)";
    let token = "шLнöGFRćhDJöjtŒOLDёDgN|gOuзя|êцYcągYÏSçюἰĉ7ŸÌOщnüfiчNpÛъуÑчжOÙгmчiggз";
    let cases = [
        ("bare", url.to_string(), format!("Alice: [LINK]({token})")),
        (
            "masked",
            format!("[Rust]({url})"),
            format!("Alice: [Rust] [LINK]({token})"),
        ),
        (
            "in parentheses",
            format!("({url})"),
            format!("Alice: [LINK]({token})"),
        ),
    ];
    for (name, content, expected) in cases {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", &content), now),
            [gc(&expected)],
            "{name}"
        );
    }
}

#[test]
fn links_without_a_scheme_in_lowercase_never_go_out_raw() {
    let links = [
        "HTTPS://example.com/a",
        "Http://example.com",
        "www.example.com",
        "WWW.example.com/a?b=1",
        "discord.gg/abc",
        "Discord.gg/abc",
        "discord.com/invite/abc",
    ];
    for link in links {
        let cases = [
            (format!("join {link} now"), "Alice: join now [link]"),
            (format!("<{link}> nice"), "Alice: nice [link]"),
            (
                format!("see [my site]({link})"),
                "Alice: see [my site] [link]",
            ),
            (format!("||{link}||"), "Alice: [link]"),
            (format!("site:{link}"), "Alice: site: [link]"),
            (format!("https://a.com/?to={link}"), "Alice: [link]"),
            (format!("https://a.com|{link}"), "Alice: [link] [link]"),
        ];
        for (content, expected) in cases {
            let (mut core, now) =
                connected_core_with(settings().with_link_encoder(LinkEncoder::Placeholder));
            assert_eq!(
                core.handle(discord("Alice", &content), now),
                [gc(expected)],
                "{content}"
            );
        }
    }
}

#[test]
fn a_link_without_a_scheme_gets_one_before_it_is_encoded() {
    let (_, token) = PRIDGE_VECTORS[2];
    let bare = "www.youtube.com/watch?v=dQw4w9WgXcQ";
    let cases = [
        ("bare", bare.to_string(), format!("Alice: [LINK]({token})")),
        (
            "in square brackets",
            format!("[{bare}]"),
            format!("Alice: [] [LINK]({token})"),
        ),
        (
            "as the text of a masked link",
            format!("[{bare}]({})", PRIDGE_VECTORS[0].0),
            format!("Alice: [LINK]({})", PRIDGE_VECTORS[0].1),
        ),
        (
            "with a scheme, as the text of a masked link",
            format!("[{0}]({0})", PRIDGE_VECTORS[0].0),
            format!("Alice: [LINK]({})", PRIDGE_VECTORS[0].1),
        ),
        (
            "as the text in front of what is no link",
            format!("[{bare}](nothing)"),
            format!("Alice: [](nothing) [LINK]({token})"),
        ),
    ];
    for (name, content, expected) in cases {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", &content), now),
            [gc(&expected)],
            "{name}"
        );
    }
}

#[test]
fn a_name_with_a_period_that_is_no_link_stays() {
    let texts = [
        "lol.ok",
        "play.example.com",
        "awww.cute",
        "www. that is funny",
        "mydiscord.gg/abc",
        "discord.com/channels/1/2",
        "http is a protocol",
    ];
    for text in texts {
        let (mut core, now) = connected_core();
        assert_eq!(
            core.handle(discord("Alice", text), now),
            [gc(&format!("Alice: {text}"))],
            "{text}"
        );
    }
}

#[test]
fn the_pages_of_gif_sites_are_images() {
    let hosts = [
        "tenor.com",
        "www.tenor.com",
        "giphy.com",
        "www.giphy.com",
        "klipy.com",
        "www.klipy.com",
    ];
    for host in hosts {
        let (mut core, now) =
            connected_core_with(settings().with_link_encoder(LinkEncoder::Placeholder));
        let content = format!("https://{host}/gifs/cat-dance");
        assert_eq!(
            core.handle(discord("Alice", &content), now),
            [gc("Alice: [image]")],
            "{host}"
        );
    }
}
