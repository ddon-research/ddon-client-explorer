//! The window over the client folder: its index from a cache, then one texture's and one
//! message file's text, each read from its own record, and one texture and one font drawn
//! in the 2D tab, one model and one collision mesh built for the 3D tab and drawn, and one
//! bank's waves and one stream decoded for the sound tab.

use ddon_client::container::Cipher;
use ddon_client_fs::{ClientFolder, FsSource};
use ddon_client_test::conformance::rom;
use ddon_gui::client::{self, CacheFile, CacheState, Client};
use ddon_gui::content::Selected;
use ddon_gui::state::{Asked, Opening, State};
use ddon_gui::tree::{Filter, Tree};
use ddon_render::{Renderer, View};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

fn client(cache: &Path) -> Client {
    let dirs = match ClientFolder::from_env() {
        ClientFolder::Available(dirs) => Some(dirs),
        ClientFolder::Unavailable(_) => None,
    }
    .expect("the folder resolves");
    let read: PathBuf = cache.to_path_buf();
    let write: PathBuf = cache.to_path_buf();
    Client {
        name: dirs.install().display().to_string(),
        rom: Some(dirs.rom.display().to_string()),
        source: Arc::new(FsSource::client(&dirs)),
        build: dirs
            .build(|path| std::fs::read(path), None)
            .expect("the build reads"),
        version: dirs.version_list(|path| std::fs::read(path)),
        cache: Some(CacheFile {
            read: Box::new(move || std::fs::read(&read)),
            write: Box::new(move |bytes| std::fs::write(&write, bytes)),
        }),
    }
}

/// The state with `client` open, its jobs run at once, its rescan left out.
fn opened(client: Client) -> State {
    let mut state = State::new(Arc::new(|job| job()), Arc::new(|| {})).expect("the cipher keys");
    state.open(client);
    state.receive();
    state
}

#[test]
fn the_tree_opens_from_the_cache_and_a_texture_and_a_message_read_as_text() {
    if rom().is_none() {
        return;
    }
    let scratch = tempfile::tempdir().expect("a scratch folder");
    let cache = scratch.path().join("index.idx");
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let first = Instant::now();
    let built = client::open(&client(&cache), &cipher).expect("the folder lists");
    eprintln!(
        "conformance: window: index built and cached in {:.1} s: {}",
        first.elapsed().as_secs_f64(),
        built.state
    );
    drop(built);
    let cached = Instant::now();
    let from_cache = client::open(&client(&cache), &cipher).expect("the cache's archives stat");
    let tree = Tree::of(&from_cache.index);
    eprintln!(
        "conformance: window: tree from the cache in {:.1} s: {}, {} records kept",
        cached.elapsed().as_secs_f64(),
        from_cache.state,
        tree.entries.len()
    );
    assert!(matches!(from_cache.state, CacheState::Cached { .. }));
    drop((from_cache, tree));
    let start = Instant::now();
    let mut state = opened(client(&cache));
    eprintln!(
        "conformance: window: tree from the cache and its rescan in {:.1} s: {:?}",
        start.elapsed().as_secs_f64(),
        state.cache
    );
    assert!(matches!(state.opening, Opening::Open(_)));
    assert!(matches!(state.cache, Some(CacheState::Rescanned { .. })));
    for (class, text) in [("rTexture", ""), ("rGUIMessage", "")] {
        let filter = Filter {
            class: Some(class.to_owned()),
            text: text.to_owned(),
            ..Filter::default()
        };
        let pass = Instant::now();
        let matching = state.tree.matching(&filter).expect("the filter applies");
        eprintln!(
            "conformance: window: {class} filter over {} records: {} kept in {} ms",
            state.tree.entries.len(),
            matching.len(),
            pass.elapsed().as_millis()
        );
        let at = *matching.first().expect("the class has a record");
        state.select(at);
        state.receive();
        state.want_text();
        state.receive();
        let entry = &state.tree.entries[at];
        let shown = state.text.clone().expect("the text is read");
        eprintln!(
            "conformance: window: {} ({} stored bytes): text {}",
            entry.slashed(),
            state.selected.as_ref().map_or(0, Selected::stored),
            shown.as_ref().map_or_else(
                |why| format!("refused: {why}"),
                |text| format!("{} bytes", text.len())
            )
        );
        assert!(shown.is_ok(), "{shown:?}");
    }
    let everything = Filter {
        text: "a".to_owned(),
        glob: "**/*.tex".to_owned(),
        ..Filter::default()
    };
    let pass = Instant::now();
    let kept = state
        .tree
        .matching(&everything)
        .expect("the filter applies");
    eprintln!(
        "conformance: window: glob and text filter: {} kept in {} ms",
        kept.len(),
        pass.elapsed().as_millis()
    );
    for (class, glob) in [("rTexture", "ui/**/*.tex"), ("rGUIFont", "**/*.gfd")] {
        let filter = Filter {
            class: Some(class.to_owned()),
            glob: glob.to_owned(),
            ..Filter::default()
        };
        let matching = state.tree.matching(&filter).expect("the filter applies");
        let at = *matching.first().expect("the class has a record");
        let pass = Instant::now();
        state.select(at);
        state.receive();
        state.want_picture();
        state.receive();
        let entry = state.tree.entries[at].slashed();
        let picture = state
            .picture
            .clone()
            .expect("the picture is read")
            .expect("the 2D tab shows the class")
            .map_err(|why| format!("{entry}: {why}"))
            .expect("the picture decodes");
        let (_, images) = state.images.clone().expect("the level is decoded");
        let images = images
            .map_err(|why| format!("{entry}: {why}"))
            .expect("the level decodes");
        eprintln!(
            "conformance: window: 2D {entry}: {}, {} images, the first {}x{}, in {} ms",
            picture.summary(),
            images.len(),
            images[0].width,
            images[0].height,
            pass.elapsed().as_millis()
        );
        assert!(images.iter().all(|image| !image.pixels.is_empty()));
    }
    three_d(&mut state);
    sounds(&mut state);
}

/// One model and one collision mesh built for the 3D tab, each drawn where there is a
/// graphics device.
fn three_d(state: &mut State) {
    let renderer = Renderer::new();
    for (class, glob) in [
        ("rModel", "**/pl000000_00.mod"),
        ("rCollision", "**/lb000_00_h00.sbc"),
    ] {
        let filter = Filter {
            class: Some(class.to_owned()),
            glob: glob.to_owned(),
            ..Filter::default()
        };
        let matching = state.tree.matching(&filter).expect("the filter applies");
        let at = *matching.first().expect("the client holds the record");
        let pass = Instant::now();
        state.select(at);
        state.receive();
        state.want_mesh();
        state.receive();
        let entry = state.tree.entries[at].slashed();
        let mesh = match state.mesh.clone() {
            Asked::Built(mesh) => mesh,
            Asked::No | Asked::Building => None,
        }
        .expect("the 3D tab builds the class")
        .map_err(|why| format!("{entry}: {why}"))
        .expect("the mesh builds");
        let built = pass.elapsed().as_millis();
        let drawn = match &renderer {
            Ok(renderer) => {
                let draw_start = Instant::now();
                let image = renderer
                    .draw(&mesh.scene, &View::square(256))
                    .expect("the mesh draws");
                let draw_ms = draw_start.elapsed().as_millis();
                let background = image.pixel(0, 0).expect("a corner");
                let covered = image
                    .pixels
                    .chunks(4)
                    .filter(|pixel| *pixel != background)
                    .count();
                assert!(covered > 0, "{entry}: nothing drawn");
                format!(
                    "{covered} of 65536 pixels drawn in {draw_ms} ms on {}",
                    renderer.adapter()
                )
            }
            Err(why) => format!("drawing unavailable ({why})"),
        };
        eprintln!(
            "conformance: window: 3D {entry}: {}, built in {built} ms; {drawn}",
            mesh.summary
        );
    }
}

/// One bank's waves and one stream decoded for the sound tab, each played to PCM (decoding
/// only: no audio device is opened).
fn sounds(state: &mut State) {
    for (class, glob) in [
        ("rSoundBank", "**/em_shl_mgc.sbkr"),
        (
            "rSoundSourceOggVorbis",
            "sound/stream/vo/jp/np/m_06/wave/npc_m_06_01.sngw",
        ),
    ] {
        let filter = Filter {
            class: Some(class.to_owned()),
            glob: glob.to_owned(),
            ..Filter::default()
        };
        let matching = state.tree.matching(&filter).expect("the filter applies");
        let at = *matching.first().expect("the client holds the record");
        let pass = Instant::now();
        state.select(at);
        state.receive();
        state.want_sounds();
        state.receive();
        let entry = state.tree.entries[at].slashed();
        let clips = match state.sounds.clone() {
            Asked::Built(clips) => clips,
            Asked::No | Asked::Building => None,
        }
        .expect("the sound tab plays the class")
        .map_err(|why| format!("{entry}: {why}"))
        .expect("the record decodes");
        let played: Vec<String> = clips
            .iter()
            .filter_map(|clip| {
                let sound = clip.sound.as_ref().ok()?;
                Some(format!("{} ({})", clip.name, sound.summary()))
            })
            .collect();
        eprintln!(
            "conformance: window: sound {entry}: {} of {} sounds decode in {} ms: {}",
            played.len(),
            clips.len(),
            pass.elapsed().as_millis(),
            played.first().map_or("", String::as_str)
        );
        for clip in clips.iter() {
            if let Err(why) = &clip.sound {
                eprintln!(
                    "conformance: window: sound {entry}: {} refused: {why}",
                    clip.name
                );
            }
        }
        assert!(!played.is_empty(), "{entry}: no sound decodes");
    }
}
