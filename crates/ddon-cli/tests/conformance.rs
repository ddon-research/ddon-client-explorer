//! Conformance on the real client folder `DDON_CLIENT_DIR` names (its `nativePC/rom`): every
//! loose file of each class the schema knows reads, writes back byte for byte, and a file of a
//! class whose PS4 layout differs (XFS, rTexture, rGUIMessage…) also crosses to it and back, but for the rMotionList files its PS4 writer refuses by name; a sample of the textures converts to
//! DDS and PNG, a sample of the waves to WAV and FLAC. The streams beside `rom`
//! (`nativePC/sound`) each read, write back byte for byte and have every Ogg page checked, and a
//! sample of them decodes to WAV. Without the folder each test reports `unavailable` and checks
//! nothing. The folder is walked once (370,000 files; tens of seconds cold).
#![expect(
    clippy::expect_used,
    reason = "the helpers outside the test functions fail the test through expect"
)]

use ddon_cli::document::{self, TextForm};
use ddon_cli::verify::{self, ClassReport, Files};
use ddon_cli::{Context, Failure, run};
use ddon_explorer::{ClientFolder, Unavailable};
use ddon_schema::Layout;
use ddon_schema::catalog::{self, ClassInfo, Kind, ResourceId};
use ddon_schema::core::{Family, FieldTable, Resource, VersionStatus};
use ddon_schema::sound_source_ogg::OggVorbis;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

mod shaders;

// The classes of each family that must round-trip every one of their files: the 21 XFS ones, and
/// every rTbl2 class with loose files that the generated table reads.
const CLASSES: [(&str, usize); 2] = [("rTbl2", 153), ("XFS", 21)];

/// The classes besides the rTbl2 tables and the standalone XFS classes whose files are counted
/// by version status.
const VERSIONED: [&str; 21] = [
    "rCollision",
    "rDDOModelMontage",
    "rEffectAnim",
    "rEffectList",
    "rEffectProvider",
    "rGUIMessage",
    "rLayout",
    "rMaterial",
    "rModel",
    "rMotionList",
    "rMsgSet",
    "rObjCollision",
    "rQuestTextData",
    "rRenderTargetTexture",
    "rScheduler",
    "rSoundBank",
    "rSoundRequest",
    "rSoundStreamRequest",
    "rStageAdjoinList",
    "rTexture",
    "rZone",
];

/// The classes whose PS4 layout is the PC's that also cross to it and back.
const SAME_CROSSED: [&str; 2] = ["rLayout", "rStageAdjoinList"];

/// One texture in this many is converted, each file name once: 1,366 of the 81,927.
const TEXTURE_SAMPLE: usize = 40;

/// One wave in this many is converted, each file name once.
const WAVE_SAMPLE: usize = 40;
// One stream in this many is decoded.
const STREAM_SAMPLE: usize = 100;

/// The folder's files, walked once for every check.
static WALKED: OnceLock<Vec<PathBuf>> = OnceLock::new();

/// The client folder's files, or `None` (reported `unavailable`) without the folder.
fn walked() -> Option<(PathBuf, &'static [PathBuf])> {
    let ClientFolder::Available(rom) = ClientFolder::from_env() else {
        eprintln!("conformance: unavailable (DDON_CLIENT_DIR names no folder)");
        return None;
    };
    let paths = WALKED.get_or_init(|| {
        let mut paths = verify::walk(&rom).expect("the folder lists");
        paths.sort();
        paths
    });
    Some((rom, paths))
}

#[test]
fn every_loose_file_of_a_known_class_round_trips() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let files = Files {
        walk: |_| Ok(WALKED.get().cloned().unwrap_or_default()),
        read: |path| std::fs::read(path),
    };
    let reports = verify::verify(&rom, Layout::Pc, &files).expect("the folder lists");
    let failed: Vec<&ClassReport> = reports
        .iter()
        .filter(|report| report.round_tripped != report.files)
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
    for (family, least) in CLASSES {
        let whole = reports
            .iter()
            .filter(|report| report.family == family && report.files > 0)
            .collect::<Vec<_>>();
        let files: usize = whole.iter().map(|report| report.files).sum();
        eprintln!(
            "conformance: {family}: {} classes, {files} files, every one round-tripped",
            whole.len()
        );
        assert!(whole.len() >= least, "{family}: {}", whole.len());
    }
    for unread in ddon_schema::tbl2::UNREAD {
        eprintln!(
            "conformance: rTbl2 unread: {} (.{}): {}",
            unread.class, unread.extension, unread.reason
        );
    }
    for ((group, status), count) in version_statuses(paths) {
        eprintln!("conformance: {group} version status: {status} {count}");
    }
    // Every class but the tables and the standalone XFS classes, of which a few have no loose
    // file, has its files.
    let classes = ResourceId::ALL.iter().map(|id| id.info());
    let classes = classes.filter(|info| !matches!(info.family, Family::Tbl2 | Family::Xfs));
    // The streams lie beside `rom`, under `nativePC/sound`: `every_stream_reads_writes_back_and_its_pages_check`.
    let classes = classes.filter(|info| info.class != OggVorbis::CLASS);
    // The shader files lie beside `rom` too: `the_shader_files_round_trip_…`.
    let classes = classes.filter(|info| !shaders::BESIDE_ROM.contains(&info.class));
    for class in classes.map(|info| info.class) {
        let report = reports.iter().find(|report| report.class == class);
        let files = report.map_or(0, |report| report.files);
        eprintln!("conformance: {class}: {files} files, every one round-tripped");
        assert!(files > 0, "{class} has no file");
    }
    let crossed = paths.iter().filter_map(|path| {
        let format = format_of(path)
            .filter(|format| widths_differ(format) || SAME_CROSSED.contains(&format.class))?;
        let pc = std::fs::read(path).expect("the file reads");
        let family = match format.family {
            Family::Class => format.class,
            family => family.name(),
        };
        let crossed = cross(format, &pc);
        // The one named refusal: an rMotionList file whose PS4 image could not say whether
        // four zeros are its data or the PS4's padding.
        if crossed == Err(ddon_schema::motion_list::PS4_AMBIGUOUS) {
            return Some((
                family,
                "were refused by the PS4 writer, which could not give them back",
            ));
        }
        assert_eq!(crossed, Ok(pc), "{}", shown(path, &rom));
        Some((family, "crossed PC to PS4 to PC"))
    });
    let mut families = BTreeMap::<(&str, &str), usize>::new();
    for key in crossed {
        *families.entry(key).or_default() += 1;
    }
    for ((family, outcome), count) in families {
        eprintln!("conformance: {count} {family} files {outcome}");
    }
}

#[test]
fn every_loose_file_imports_back_from_its_json_and_yaml_export() {
    use rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let files: Vec<(&PathBuf, &ClassInfo)> = paths
        .iter()
        .filter_map(|path| Some((path, format_of(path)?)))
        .collect();
    // Each file is read once and goes through both forms.
    let rom = rom.as_path();
    let failures: Vec<String> = files
        .par_iter()
        .flat_map_iter(|&(path, format)| {
            let bytes = std::fs::read(path).expect("the file reads");
            [TextForm::Json, TextForm::Yaml]
                .into_iter()
                .filter_map(move |form| match through(format, &bytes, form) {
                    Ok(back) if back == bytes => None,
                    Ok(_) => Some(format!("{form:?} {}: differs", shown(path, rom))),
                    Err(error) => Some(format!("{form:?} {}: {error}", shown(path, rom))),
                })
        })
        .collect();
    let mut families = BTreeMap::<&str, (usize, usize)>::new();
    let mut classes = std::collections::BTreeSet::new();
    for (_, format) in &files {
        let family = families.entry(format.family.name()).or_default();
        family.0 += 1;
        if classes.insert(format.class) {
            family.1 += 1;
        }
    }
    for (family, (count, classes)) in families {
        eprintln!("conformance: export: {family}: {classes} classes, {count} files");
    }
    eprintln!(
        "conformance: export: {} files, each through JSON and YAML: {} failures",
        files.len(),
        failures.len()
    );
    let shown = &failures[..failures.len().min(20)];
    assert!(failures.is_empty(), "{} failed: {shown:#?}", failures.len());
}

/// A file exported as a document and imported back, the texture's pixels through memory.
/// The rTbl2 files, and those of each [`VERSIONED`] class, counted by version status.
fn version_statuses(paths: &[PathBuf]) -> BTreeMap<(&'static str, &'static str), usize> {
    let mut statuses = BTreeMap::new();
    for path in paths {
        let Some(info) = format_of(path) else {
            continue;
        };
        let group = if info.family == Family::Tbl2 {
            "rTbl2"
        } else if info.family == Family::Xfs || VERSIONED.contains(&info.class) {
            info.class
        } else {
            continue;
        };
        let Kind::Resource(id) = info.kind;
        let bytes = std::fs::read(path).expect("the file reads");
        let model = id
            .read(&bytes, Layout::Pc)
            .expect("the file read once already");
        let status = match model.version_status() {
            VersionStatus::Season2 => "season2",
            VersionStatus::Other(_) => "other",
            VersionStatus::Unknown(_) => "unknown",
        };
        *statuses.entry((group, status)).or_default() += 1;
    }
    statuses
}

fn through(format: &ClassInfo, bytes: &[u8], form: TextForm) -> Result<Vec<u8>, String> {
    let exported = document::export(format, bytes, Layout::Pc, form, "t.pixels")
        .map_err(|error| format!("export: {error}"))?;
    let pixels = exported.pixels.unwrap_or_default();
    let imported = document::import(&exported.document, form, None, |_| Ok(pixels))
        .map_err(|error| format!("import: {error}"))?;
    Ok(imported.bytes)
}

/// Every `.gmd` file's package, its hashes, flags, links and hash table left out for the writer
/// to compute, writes; those whose chains hold their keys in the writer's order write back
/// byte for byte.
#[test]
fn every_message_package_writes_without_its_derived_fields() {
    use ddon_schema::gui_message::{GuiMessage, Package};
    use rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    let gmd: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| format_of(path).is_some_and(|format| format.class == GuiMessage::CLASS))
        .collect();
    let strip = |package: &mut Package| {
        package.hash_table = None;
        for key in &mut package.indices {
            key.same_hash_different_name = None;
            key.hash_a = None;
            key.hash_b = None;
            key.link = None;
        }
    };
    let outcomes: Vec<Result<bool, String>> = gmd
        .par_iter()
        .map(|path| {
            let bytes = std::fs::read(path).expect("the file reads");
            let GuiMessage::V10302(mut package) =
                GuiMessage::read(&bytes, Layout::Pc).expect("the file read once already")
            else {
                return Ok(true);
            };
            strip(&mut package);
            GuiMessage::V10302(package)
                .write(Layout::Pc)
                .map(|written| written == bytes)
                .map_err(|error| format!("{}: {error}", shown(path, &rom)))
        })
        .collect();
    let same = outcomes
        .iter()
        .filter(|outcome| outcome == &&Ok(true))
        .count();
    let refused: Vec<&String> = outcomes
        .iter()
        .filter_map(|outcome| outcome.as_ref().err())
        .collect();
    eprintln!(
        "conformance: rGUIMessage without its derived fields: {} files, {same} byte for byte, {} refused",
        gmd.len(),
        refused.len()
    );
    assert!(refused.is_empty(), "{refused:#?}");
}

/// A file's model with its derived ranges and totals left out, written: `None` for another
/// version.
type Stripped = fn(&[u8]) -> Option<Result<Vec<u8>, ddon_schema::Error>>;

/// Every file of the classes whose ranges and totals derive from the rest of the model writes
/// back byte for byte with those left out for the writer to compute.
/// Each class whose ranges and totals derive from the rest of the model, with its file's
/// model written with those left out.
fn stripped_classes() -> [(&'static str, Stripped); 5] {
    use ddon_schema::collision::{Collision, CollisionVersion};
    use ddon_schema::model::ModelFile;
    use ddon_schema::sound_bank::SoundBank;
    use ddon_schema::sound_request::SoundRequest;
    use ddon_schema::stream_request::SoundStreamRequest;
    [
        (SoundBank::CLASS, |bytes| {
            let Ok(SoundBank::V4(mut bank)) = SoundBank::read(bytes, Layout::Pc) else {
                return None;
            };
            for program in &mut bank.programs {
                program.first_element = None;
            }
            Some(SoundBank::V4(bank).write(Layout::Pc))
        }),
        (SoundRequest::CLASS, |bytes| {
            let Ok(SoundRequest::V3(mut request)) = SoundRequest::read(bytes, Layout::Pc) else {
                return None;
            };
            for set in &mut request.speaker_sets {
                set.speaker = None;
            }
            Some(SoundRequest::V3(request).write(Layout::Pc))
        }),
        (SoundStreamRequest::CLASS, |bytes| {
            let Ok(SoundStreamRequest::V2(mut request)) =
                SoundStreamRequest::read(bytes, Layout::Pc)
            else {
                return None;
            };
            for set in &mut request.speaker_sets {
                set.speaker = None;
            }
            for curve in &mut request.curves {
                curve.element = None;
            }
            Some(SoundStreamRequest::V2(request).write(Layout::Pc))
        }),
        (Collision::CLASS, |bytes| {
            let Ok(mut collision) = Collision::read(bytes, Layout::Pc) else {
                return None;
            };
            let CollisionVersion::V2011120600(mesh) = &mut collision.version else {
                return None;
            };
            for part in &mut mesh.parts {
                part.leaf_index = None;
                part.triangle_index = None;
                part.vertex_index = None;
            }
            Some(collision.write(Layout::Pc))
        }),
        (ModelFile::CLASS, |bytes| {
            let Ok(ModelFile::V210(mut model)) = ModelFile::read(bytes, Layout::Pc) else {
                return None;
            };
            model.vertex_num = None;
            model.polygon_num = None;
            Some(ModelFile::V210(model).write(Layout::Pc))
        }),
    ]
}

#[test]
fn every_ranged_file_writes_back_without_its_derived_fields() {
    use rayon::prelude::*;
    let Some((rom, paths)) = walked() else {
        return;
    };
    for (class, stripped) in stripped_classes() {
        let files: Vec<&PathBuf> = paths
            .iter()
            .filter(|path| format_of(path).is_some_and(|format| format.class == class))
            .collect();
        let differ: Vec<String> = files
            .par_iter()
            .filter_map(|path| {
                let bytes = std::fs::read(path).expect("the file reads");
                match stripped(&bytes)? {
                    Ok(written) if written == bytes => None,
                    Ok(_) => Some(format!("{}: differs", shown(path, &rom))),
                    Err(error) => Some(format!("{}: {error}", shown(path, &rom))),
                }
            })
            .collect();
        eprintln!(
            "conformance: {class} without its derived fields: {} files, {} byte for byte",
            files.len(),
            files.len() - differ.len()
        );
        let shown = &differ[..differ.len().min(20)];
        assert!(differ.is_empty(), "{class}: {shown:#?}");
    }
}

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
    let context = Context {
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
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

#[test]
fn a_sample_of_the_waves_converts_to_wav_and_flac() {
    let Some((rom, paths)) = walked() else {
        return;
    };
    let waves: Vec<&PathBuf> = paths
        .iter()
        .filter(|path| {
            format_of(path).is_some_and(|info| info.kind == Kind::Resource(ResourceId::Wave))
        })
        .collect();
    let mut names = std::collections::BTreeSet::new();
    let sample: Vec<&str> = waves
        .iter()
        .step_by(WAVE_SAMPLE)
        .filter(|path| names.insert(path.file_name().map(std::ffi::OsStr::to_ascii_lowercase)))
        .map(|path| path.to_str().expect("a UTF-8 client path"))
        .collect();
    let out = tempfile::tempdir().expect("a temporary folder");
    let out = out.path().to_str().expect("a UTF-8 temporary path");
    for target in ["wav", "flac"] {
        let mut argv = vec!["sound"];
        argv.extend(&sample);
        argv.extend(["--to", target, "--out", out]);
        let (result, output) = run_cli(&argv);
        assert!(result.is_ok(), "{target} under {}: {output}", rom.display());
        for line in output.lines() {
            eprintln!("conformance: sound --to {target}: {line}");
        }
        let converted = format!("converted\t{}", sample.len());
        assert!(output.lines().any(|line| line == converted), "{output}");
    }
}

/// The PC client's streams, `nativePC/sound` beside `rom`, sorted; `None` (reported
/// `unavailable`) without that folder.
fn streams(rom: &Path) -> Option<Vec<PathBuf>> {
    let folder = rom.parent().map(|native| native.join("sound"));
    let Some(folder) = folder.filter(|folder| folder.is_dir()) else {
        eprintln!("conformance: streams unavailable (no nativePC/sound beside rom)");
        return None;
    };
    let mut streams: Vec<PathBuf> = verify::walk(&folder)
        .expect("the streams list")
        .into_iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == OggVorbis::EXTENSION)
        })
        .collect();
    streams.sort();
    Some(streams)
}

#[test]
fn every_stream_reads_writes_back_and_its_pages_check() {
    use rayon::prelude::*;
    let Some((rom, _)) = walked() else {
        return;
    };
    let Some(streams) = streams(&rom) else {
        return;
    };
    let checked: Vec<Result<([u8; 4], usize), String>> = streams
        .par_iter()
        .map(|path| {
            let bytes = std::fs::read(path).expect("the stream reads");
            let failed = |error: ddon_schema::Error| format!("{}: {error}", shown(path, &rom));
            let stream = OggVorbis::read(&bytes, Layout::Pc).map_err(failed)?;
            let pages = stream.checked_pages().map_err(failed)?;
            if stream.write(Layout::Pc).map_err(failed)? != bytes {
                return Err(format!("{}: differs", shown(path, &rom)));
            }
            Ok((stream.key, pages))
        })
        .collect();
    let mut keys = BTreeMap::<String, usize>::new();
    let mut pages = 0;
    let mut failures = Vec::new();
    for result in checked {
        match result {
            Ok((key, count)) => {
                *keys
                    .entry(String::from_utf8_lossy(&key).into_owned())
                    .or_default() += 1;
                pages += count;
            }
            Err(failure) => failures.push(failure),
        }
    }
    for (key, count) in &keys {
        eprintln!("conformance: rSoundSourceOggVorbis key {key:?}: {count} files");
    }
    eprintln!(
        "conformance: rSoundSourceOggVorbis: {} files, {pages} pages, every CRC-32 checked: {} \
         failures",
        streams.len(),
        failures.len()
    );
    let shown = &failures[..failures.len().min(20)];
    assert!(failures.is_empty(), "{} failed: {shown:#?}", failures.len());
    assert!(!streams.is_empty(), "no stream under nativePC/sound");
}

#[test]
fn a_sample_of_the_streams_decodes_to_wav() {
    let Some((rom, _)) = walked() else {
        return;
    };
    let Some(streams) = streams(&rom) else {
        return;
    };
    let mut names = std::collections::BTreeSet::new();
    let sample: Vec<&str> = streams
        .iter()
        .step_by(STREAM_SAMPLE)
        .filter(|path| names.insert(path.file_name().map(std::ffi::OsStr::to_ascii_lowercase)))
        .map(|path| path.to_str().expect("a UTF-8 client path"))
        .collect();
    let out = tempfile::tempdir().expect("a temporary folder");
    let mut argv = vec!["sound"];
    argv.extend(&sample);
    let folder = out.path().to_str().expect("a UTF-8 temporary path");
    argv.extend(["--to", "wav", "--out", folder]);
    let (result, output) = run_cli(&argv);
    assert!(result.is_ok(), "{output}");
    let converted = format!("converted\t{}", sample.len());
    assert!(output.lines().any(|line| line == converted), "{output}");
    let mut shapes = BTreeMap::<(u32, u16), (usize, u64)>::new();
    let (mut shortest, mut longest) = (u64::MAX, 0);
    for path in &sample {
        let name = Path::new(path).with_extension("wav");
        let name = name.file_name().expect("a file name");
        let wav = hound::WavReader::open(out.path().join(name)).expect("the WAV reads");
        let spec = wav.spec();
        let frames = u64::from(wav.duration());
        assert!(frames > 0, "{path}: no sample");
        let shape = shapes.entry((spec.sample_rate, spec.channels)).or_default();
        shape.0 += 1;
        shape.1 += frames;
        let millis = frames * 1000 / u64::from(spec.sample_rate);
        shortest = shortest.min(millis);
        longest = longest.max(millis);
    }
    for ((rate, channels), (count, frames)) in shapes {
        eprintln!(
            "conformance: sound .sngw: {count} streams at {rate} Hz, {channels} channels, \
             {} s in all",
            frames / u64::from(rate)
        );
    }
    eprintln!(
        "conformance: sound .sngw: {} of {} streams (one in {STREAM_SAMPLE}, each name once) \
         decoded to WAV, {shortest} ms to {longest} ms",
        sample.len(),
        streams.len()
    );
}

/// The CLI run over the real file system.
fn run_cli(args: &[&str]) -> (Result<(), Failure>, String) {
    let context = Context {
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: verify::walk,
            read: |path| std::fs::read(path),
        },
    };
    let mut output = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context, &mut output);
    (result, String::from_utf8(output).expect("UTF-8"))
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

fn format_of(path: &Path) -> Option<&'static ClassInfo> {
    let extension = path.extension().and_then(|extension| extension.to_str());
    extension.and_then(catalog::by_extension)
}

/// Whether the class's PS4 layout differs from the PC's, so its files cross between them.
fn widths_differ(format: &ClassInfo) -> bool {
    format.ps4.differs()
}

/// A PC file written at the PS4 width, read there and written back at the PC width.
fn cross(format: &ClassInfo, pc: &[u8]) -> Result<Vec<u8>, ddon_schema::Error> {
    let ps4 = format.convert(pc, Layout::Pc, Layout::Ps4)?;
    format.convert(&ps4, Layout::Ps4, Layout::Pc)
}

fn shown(path: &Path, rom: &Path) -> String {
    path.strip_prefix(rom).unwrap_or(path).display().to_string()
}
