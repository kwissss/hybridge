use std::fmt::Write;
use std::{env, fs, path::Path};

use resvg::{tiny_skia, usvg};
use sha2::{Digest, Sha256};

// Discord takes no SVG for an emoji, and recommends 128x128.
const SIZE: u32 = 128;
const SOURCES: &str = "assets/emojis";
const NETWORTH: &str = "assets/skyhelper-networth";

fn main() {
    let out = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    emojis(Path::new(&out));
    networth_files(Path::new(&out));
}

// `networth_files.rs` lists the scripts of skyhelper-networth by their path in it.
fn networth_files(out: &Path) {
    println!("cargo:rerun-if-changed={NETWORTH}");
    let mut paths = Vec::new();
    let mut folders = vec![Path::new(NETWORTH).to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", folder.display()))
        {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "js") {
                paths.push(path);
            }
        }
    }
    paths.sort();
    let mut list = String::from("const FILES: &[(&str, &str)] = &[\n");
    for path in paths {
        let name = path.strip_prefix(NETWORTH).expect("a path in the folder");
        let source = fs::canonicalize(&path).expect("the file exists");
        writeln!(list, "    ({name:?}, include_str!({source:?})),").expect("writing to a String");
    }
    list.push_str("];\n");
    fs::write(out.join("networth_files.rs"), list)
        .unwrap_or_else(|err| panic!("cannot write networth_files.rs: {err}"));
}

// Each SVG in assets/emojis becomes a PNG of the same name, and `emojis.rs` lists them by name.
// `emoji_art.rs` lists the art of each PNG, which src/heads.rs takes of a face in the same way.
fn emojis(out: &Path) {
    println!("cargo:rerun-if-changed={SOURCES}");
    let mut names: Vec<String> = fs::read_dir(SOURCES)
        .unwrap_or_else(|err| panic!("cannot read {SOURCES}: {err}"))
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "svg"))
        .map(|path| {
            path.file_stem()
                .expect("an SVG has a name")
                .to_string_lossy()
                .into()
        })
        .collect();
    names.sort();
    let mut list = String::from("const EMOJI_IMAGES: &[(&str, &[u8])] = &[\n");
    let mut arts = String::from("const EMOJI_ART: &[(&str, &str)] = &[\n");
    for name in names {
        let svg = format!("{SOURCES}/{name}.svg");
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
        let art: String = Sha256::digest(&png)[..8]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        writeln!(arts, "    (\"{name}\", \"{art}\"),").expect("writing to a String");
        fs::write(out.join(format!("{name}.png")), png)
            .unwrap_or_else(|err| panic!("cannot write {name}.png: {err}"));
        writeln!(
            list,
            "    (\"{name}\", include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{name}.png\"))),"
        )
        .expect("writing to a String");
    }
    list.push_str("];\n");
    arts.push_str("];\n");
    fs::write(out.join("emojis.rs"), list)
        .unwrap_or_else(|err| panic!("cannot write emojis.rs: {err}"));
    fs::write(out.join("emoji_art.rs"), arts)
        .unwrap_or_else(|err| panic!("cannot write emoji_art.rs: {err}"));
}
