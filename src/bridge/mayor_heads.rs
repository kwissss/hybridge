use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;

use super::discord_text::OutsideText;
use super::{Action, Core, HeadEmoji};

// A mayor of SkyBlock whose skin texture is known, by the name in lowercase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mayor {
    name: &'static str,
    // The ID of the skin on Minecraft's texture server. The head service draws a face from it as
    // from a UUID.
    pub texture: &'static str,
}

const fn mayor(name: &'static str, texture: &'static str) -> Mayor {
    Mayor { name, texture }
}

const MAYORS: [Mayor; 12] = [
    mayor(
        "aatrox",
        "c1bdf505bb8c0f1f3365a03032de1931663ff71c57e022558de312b8f1b5c445",
    ),
    mayor(
        "cole",
        "16422de08848952d1cbead66bbbad6f07191bdcc952f3d1036aeb0c22938f39b",
    ),
    mayor(
        "diana",
        "83cc1cf672a4b2540be346ead79ac2d9ed19d95b6075bf95be0b6d0da61377be",
    ),
    mayor(
        "diaz",
        "9cf4737cd444b590545734a6408cbe23c182f4283f167a3e3c09532ccbef17f9",
    ),
    mayor(
        "finnegan",
        "e7747fbee9fb39be39b00d3d483eb2f88b4bae82417ab5cb1b1aa930dd7b6689",
    ),
    mayor(
        "foxy",
        "3485a717fa0f51d7fadc66a5d5e9853905bef914e3b2848a2f128e63d2db87",
    ),
    mayor(
        "marina",
        "807fc9bee8d3344e840e4031a37249a4c3c87fc80cf16432cc5c2153d1f9c53d",
    ),
    mayor(
        "paul",
        "1b59c43d8dbccfd7ec6e6394b6304b70d4ed315add0494ee77c733f41818c73a",
    ),
    mayor(
        "dante",
        "5af658e00ac0d0ce0686e79f59c067b9577c01ba57ad8c6575db8490c3161772",
    ),
    mayor(
        "derpy",
        "f450d12692886c47b078a38f4d492acfe61216e2d0237ab82433409b3046b464",
    ),
    mayor(
        "jerry",
        "822d8e751c8f2fd4c8942c44bdb2f5ca4d8ae8e575ed3eb34c18a86e93b",
    ),
    mayor(
        "scorpius",
        "b386737afaf804f173e07750b77792ec1769a007a3b6170b7f7c382149bfc78c",
    ),
];

impl Mayor {
    // Never a name of 32 characters, as the head emoji of a player has.
    pub fn emoji_name(self) -> String {
        format!("mayor_{}", self.name)
    }
}

#[derive(Default)]
pub(super) struct MayorHeads {
    ids: HashMap<Mayor, NonZeroU64>,
    // Those that the app lacked at the start and that no upload was tried for yet.
    missing: VecDeque<Mayor>,
}

impl MayorHeads {
    // The head of the mayor with this name and then the gap, or nothing without a head.
    pub(super) fn before(&self, name: &OutsideText, gap: &str) -> String {
        (self.ids.iter())
            .find(|(mayor, _)| mayor.name.eq_ignore_ascii_case(name.plain()))
            .map_or_else(String::new, |(mayor, id)| {
                format!("<:{}:{id}>{gap}", mayor.emoji_name())
            })
    }
}

impl Core {
    // The players' heads and the marks must be listed first, so the uploads of the marks take
    // their places before a mayor does.
    pub(super) fn mayor_heads_listed(&mut self, emojis: Option<&[HeadEmoji]>) -> Vec<Action> {
        // Without the list, an upload could make a second emoji of a name.
        let Some(emojis) = emojis else {
            return Vec::new();
        };
        for mayor in MAYORS {
            let name = mayor.emoji_name();
            match emojis.iter().find(|emoji| emoji.name == name) {
                Some(emoji) => {
                    self.mayor_heads.ids.insert(mayor, emoji.id);
                }
                None => self.mayor_heads.missing.push_back(mayor),
            }
        }
        self.next_mayor_head()
    }

    pub(super) fn mayor_head_uploaded(
        &mut self,
        mayor: Mayor,
        emoji: Option<NonZeroU64>,
    ) -> Vec<Action> {
        self.upload_ended(emoji.is_some());
        if let Some(id) = emoji {
            self.mayor_heads.ids.insert(mayor, id);
        }
        self.next_mayor_head()
    }

    fn next_mayor_head(&mut self) -> Vec<Action> {
        let Some(mayor) = self.mayor_heads.missing.pop_front() else {
            return Vec::new();
        };
        if !self.room_for_mayor() {
            self.mayor_heads.missing.clear();
            return Vec::new();
        }
        vec![Action::UploadMayorHead(mayor)]
    }
}
