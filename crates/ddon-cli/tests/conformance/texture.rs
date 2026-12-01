//! The texture classes: their files are counted by version status, and a sample of the
//! textures converts to DDS and PNG.

use crate::support::{FamilyInfo, context, format_of, walked};
use ddon_cli::run;
use ddon_schema::Layout;
use ddon_schema::catalog::{Kind, ResourceId};
use ddon_schema::core::FieldTable;
use std::path::{Path, PathBuf};

pub(crate) const FAMILY: FamilyInfo = FamilyInfo {
    versioned: &["rRenderTargetTexture", "rTexture"],
    ..FamilyInfo::NONE
};

/// One texture in this many is converted, each file name once: 1,366 of the 81,927.
const TEXTURE_SAMPLE: usize = 40;

#[test]
fn a_sample_of_the_textures_converts_to_dds_and_png() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    // One texture in TEXTURE_SAMPLE and the first of each format code, each file name once,
    // since the outputs share a folder.
    let textures: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| {
            format_of(path).is_some_and(|info| info.kind == Kind::Resource(ResourceId::Texture))
        })
        .collect();
    let mut codes = std::collections::BTreeSet::new();
    let firsts = textures
        .iter()
        .filter(|path| codes.insert(format_code(path)))
        .copied();
    let mut names = std::collections::BTreeSet::new();
    let sample: Vec<&str> = textures
        .iter()
        .step_by(TEXTURE_SAMPLE)
        .copied()
        .chain(firsts)
        .filter(|path| names.insert(path.file_name()))
        .map(|path| path.to_str().expect("a UTF-8 client path"))
        .collect();
    eprintln!(
        "conformance: {} textures, format codes {codes:?}",
        textures.len()
    );
    let out = tempfile::tempdir().expect("a temporary folder");
    let out = out.path().to_str().expect("a UTF-8 temporary path");
    let context = context();
    for target in ["dds", "png"] {
        let mut argv = vec!["ddon-client-explorer", "texture"];
        argv.extend(&sample);
        argv.extend(["--to", target, "--out", out]);
        let mut output = Vec::new();
        let result = run(argv, &context, &mut output);
        let output = String::from_utf8(output).expect("UTF-8");
        assert!(result.is_ok(), "{target} under {}: {output}", rom.display());
        for line in output.lines() {
            eprintln!("conformance: texture --to {target}: {line}");
        }
        let converted = format!("converted\t{}", sample.len());
        assert!(output.lines().any(|line| line == converted), "{output}");
    }
}

/// A texture's format code, read from its header alone: the byte the `format` bit field starts
/// at, after the bit fields its word's row lists before it.
fn format_code(path: &Path) -> u8 {
    use std::io::Read;
    let rows = ddon_schema::texture::Texture::field_table(Layout::Pc);
    let format = rows
        .iter()
        .position(|row| row.name == "format")
        .expect("the header has a format");
    let word = rows[format]
        .offset
        .expect("the format's word has an offset");
    let shift: usize = rows[..format]
        .iter()
        .filter(|row| row.offset == Some(word))
        .map(|row| {
            let (_, bits) = row.kind.split_once(" : ").expect("a bit field");
            bits.parse::<usize>().expect("its width")
        })
        .sum();
    let at = word + shift / 8;
    let mut head = vec![0; at + 1];
    let mut file = std::fs::File::open(path).expect("the file opens");
    file.read_exact(&mut head).expect("the header reads");
    head[at]
}
