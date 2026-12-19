// Hypixel spaces its text with empty lines and frames an answer with dashed dividers. Both are
// layout, so they end here, where game text comes in: an empty line goes, and a divider becomes a
// boundary that is not text.

// Hypixel's dividers are longer. A player's chat line starts with its chat's prefix, so it cannot
// start with them.
const DIVIDER: &str = "----------";

// Where an answer starts or ends, as a divider showed it.
#[derive(Clone, Debug, PartialEq)]
pub struct Boundary {
    // The number of lines of the text before it.
    pub after: usize,
    // A titled divider's title, as in "-----  Guild: Message Of The Day  -----".
    pub title: Option<String>,
}

pub struct GameText {
    pub text: String,
    // The colors that start at byte offsets of the text.
    pub colors: Vec<(usize, u32)>,
    pub boundaries: Vec<Boundary>,
}

// None for a packet that holds neither text nor a boundary.
pub fn read(raw: &str, colors: &[(usize, u32)]) -> Option<GameText> {
    let mut text = String::new();
    let mut kept_colors = Vec::new();
    let mut boundaries = Vec::new();
    let mut lines = 0;
    let mut start = 0;
    for raw_line in raw.split('\n') {
        let line_start = start;
        start += raw_line.len() + 1;
        if raw_line.trim().is_empty() {
            continue;
        }
        if raw_line.trim_start().starts_with(DIVIDER) {
            let title = raw_line.trim_matches(|c| c == '-' || c == ' ');
            boundaries.push(Boundary {
                after: lines,
                title: (!title.is_empty()).then(|| title.to_string()),
            });
            continue;
        }
        // Hypixel at times glues a divider to the end of a line. A line with ": " is chat, whose
        // dashes are a player's.
        let glued = raw_line.trim_end();
        let glued = glued
            .strip_suffix(DIVIDER)
            .filter(|_| !raw_line.contains(": "))
            .map(|rest| rest.trim_end_matches('-').trim_end());
        let kept = glued.unwrap_or(raw_line);
        if lines > 0 {
            text.push('\n');
        }
        copy_colors(
            colors,
            line_start..line_start + kept.len(),
            text.len(),
            &mut kept_colors,
        );
        text.push_str(kept);
        lines += 1;
        if glued.is_some() {
            boundaries.push(Boundary {
                after: lines,
                title: None,
            });
        }
    }
    (lines > 0 || !boundaries.is_empty()).then_some(GameText {
        text,
        colors: kept_colors,
        boundaries,
    })
}

// The colors of the raw bytes in `kept`, moved to `to` in the new text. A color that started
// before the kept bytes still holds at their start.
fn copy_colors(
    colors: &[(usize, u32)],
    kept: std::ops::Range<usize>,
    to: usize,
    out: &mut Vec<(usize, u32)>,
) {
    let held = colors
        .iter()
        .take_while(|(offset, _)| *offset < kept.start)
        .last();
    if let Some(&(_, color)) = held
        && !colors.iter().any(|(offset, _)| *offset == kept.start)
    {
        out.push((to, color));
    }
    out.extend(
        colors
            .iter()
            .filter(|(offset, _)| kept.contains(offset))
            .map(|&(offset, color)| (to + offset - kept.start, color)),
    );
}
