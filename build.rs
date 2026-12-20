use std::{env, fs, path::Path};

use resvg::{tiny_skia, usvg};

// Discord takes no SVG for an emoji, and recommends 128x128.
const SIZE: u32 = 128;
const MARKS: [&str; 3] = ["setup_done", "setup_todo", "setup_next"];

fn main() {
    let out = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    for mark in MARKS {
        let svg = format!("assets/emojis/{mark}.svg");
        println!("cargo:rerun-if-changed={svg}");
        let data = fs::read(&svg).unwrap_or_else(|err| panic!("cannot read {svg}: {err}"));
        let tree = usvg::Tree::from_data(
            &data,
            &usvg::Options::default(),
            &usvg::Resolvers::default(),
        )
        .unwrap_or_else(|err| panic!("cannot parse {svg}: {err}"));
        let mut pixmap = tiny_skia::Pixmap::new(SIZE, SIZE).expect("the size is not zero");
        let size = tree.size();
        let scale = tiny_skia::Transform::from_scale(
            SIZE as f32 / size.width(),
            SIZE as f32 / size.height(),
        );
        resvg::render(&tree, scale, &mut pixmap.as_mut());
        let png = pixmap.encode_png().expect("a pixmap encodes as PNG");
        fs::write(Path::new(&out).join(format!("{mark}.png")), png)
            .unwrap_or_else(|err| panic!("cannot write {mark}.png: {err}"));
    }
}
