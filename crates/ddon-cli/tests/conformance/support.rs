//! What every family's checks share: the test kit's conformance helpers, and the CLI over the
//! real file system.

pub(crate) use ddon_client_test::conformance::*;

use ddon_cli::{Context, Failure, run};
use ddon_client_fs::verify::Files;
use ddon_client_fs::{ClientFolder, Unavailable};
use std::path::Path;

/// The CLI's context over the real file system.
pub(crate) fn context() -> Context {
    Context {
        renderer: ddon_render::Renderer::new,
        client_from_env: ClientFolder::Unavailable(Unavailable::NotNamed),
        is_dir: Path::is_dir,
        files: Files {
            walk: ddon_client_fs::walk,
            read: |path| std::fs::read(path),
        },
    }
}

use ddon_client::ClientBuild;
use ddon_client::catalog::{self, ClassInfo};
use ddon_client::container::Cipher;
use ddon_client::document::{Placement, TextForm};
use ddon_client::dti;
use ddon_client::enrich::{Enricher, Resources, Translation};
use ddon_client::index::ByteSource;
use ddon_client_fs::{ArchiveIndex, FsSource, TableCache, entry_file};
use ddon_export::document::{self, ClientEnricher, ClientReader, Views};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The CLI run over the real file system.
pub(crate) fn run_cli(args: &[&str]) -> (Result<(), Failure>, String) {
    let mut output = Vec::new();
    let argv = std::iter::once("ddon-client-explorer").chain(args.iter().copied());
    let result = run(argv, &context(), &mut output);
    (result, String::from_utf8(output).expect("UTF-8"))
}

type KeysCache = Mutex<HashMap<(&'static str, bool), Arc<OnceLock<BTreeSet<String>>>>>;

pub(crate) struct SharedEnrich {
    rom: PathBuf,
    build: ClientBuild,
    plain: ClientEnricher,
    pub(crate) translated: Option<ClientEnricher>,
    keys_cache: KeysCache,
}

pub(crate) fn shared_enrich() -> Option<&'static SharedEnrich> {
    static SHARED: OnceLock<Option<SharedEnrich>> = OnceLock::new();
    SHARED
        .get_or_init(|| {
            let ClientFolder::Available(dirs) = ClientFolder::from_env() else {
                eprintln!("conformance: enrich: unavailable (DDON_CLIENT_DIR names no folder)");
                return None;
            };
            let build = dirs
                .build(|path| std::fs::read(path), None)
                .expect("client build");
            let index: Arc<OnceLock<Option<ArchiveIndex>>> = Arc::new(OnceLock::new());
            let make_resources = |index: Arc<OnceLock<Option<ArchiveIndex>>>,
                                  rom: PathBuf|
             -> Resources {
                Box::new(move |id| {
                    let index = index
                        .get_or_init(|| load_archive_index(&rom, build))
                        .as_ref()?;
                    let holder = index.holders_of_key(id).first()?;
                    let path = holder.info.path_text();
                    let file = entry_file(&path, &dti::extension_of(holder.info.type_id)).ok()?;
                    let document = Path::new(index.archive_of(holder))
                        .with_extension("")
                        .join(file);
                    let slashed = document
                        .components()
                        .filter_map(|c| match c {
                            std::path::Component::Normal(p) => p.to_str(),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("/");
                    Some(ddon_client::enrich::ResourceFile {
                        path,
                        document: format!("{slashed}.json"),
                    })
                })
            };
            let rom_for_read = dirs.rom.clone();
            let plain_read: ClientReader =
                Box::new(move |path| std::fs::read(rom_for_read.join(path)).ok());
            let plain = Enricher::new(plain_read, None)
                .with_resources(make_resources(Arc::clone(&index), dirs.rom.clone()))
                .with_placement(Placement::Inline);

            let csv = find_translation_csv(&dirs.rom);
            let translated = csv.map(|csv_path| {
                let bytes = std::fs::read(&csv_path).expect("translation CSV reads");
                let translation = Translation::read(&bytes).expect("translation CSV parses");
                let rom_for_tr = dirs.rom.clone();
                let tr_read: ClientReader =
                    Box::new(move |path| std::fs::read(rom_for_tr.join(path)).ok());
                Enricher::new(tr_read, Some(translation))
                    .with_resources(make_resources(Arc::clone(&index), dirs.rom.clone()))
                    .with_placement(Placement::Inline)
            });

            Some(SharedEnrich {
                rom: dirs.rom,
                build,
                plain,
                translated,
                keys_cache: Mutex::new(HashMap::new()),
            })
        })
        .as_ref()
}

pub(crate) fn find_translation_csv(rom: &Path) -> Option<PathBuf> {
    [
        rom.parent().map(|parent| parent.join("gmd.csv")),
        rom.parent()
            .and_then(|parent| parent.parent())
            .map(|parent| parent.join("gmd.csv")),
    ]
    .into_iter()
    .flatten()
    .find(|path| path.is_file())
}

fn load_archive_index(rom: &Path, build: ClientBuild) -> Option<ArchiveIndex> {
    let source = FsSource::archives(rom);
    let cipher = Cipher::pc().ok()?;
    let cache_dir = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CACHE_HOME"))
        .map(PathBuf::from);
    if let Some(base) = cache_dir {
        let dir = base.join("ddon-client-explorer").join("index");
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                if let Ok(bytes) = std::fs::read(entry.path())
                    && let Ok(cache) = TableCache::read(&bytes)
                    && !cache.is_empty()
                {
                    let names = cache.names();
                    let stamped = ddon_client_fs::stamps(&source, &names);
                    let built =
                        ArchiveIndex::build_cached(&source, &stamped, &cipher, cache, build);
                    if built.cache_unchanged() {
                        return Some(built.index);
                    }
                }
            }
        }
    }
    let names = source.names().ok()?;
    Some(ArchiveIndex::build(&source, &names, &cipher, build))
}

fn resource_format_of(path: &Path) -> Option<&'static ClassInfo> {
    let extension = path.extension()?.to_str()?;
    catalog::by_file_extension(extension).or_else(|| {
        catalog::all()
            .iter()
            .find(|info| info.extension.eq_ignore_ascii_case(extension))
    })
}

pub(crate) fn with_enriched_keys(
    shared: &SharedEnrich,
    relative: &'static str,
    use_translation: bool,
    collect_keys: fn(&Value) -> BTreeSet<String>,
    check: impl FnOnce(&BTreeSet<String>),
) {
    let cell = {
        let mut cache = shared
            .keys_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        Arc::clone(
            cache
                .entry((relative, use_translation))
                .or_insert_with(|| Arc::new(OnceLock::new())),
        )
    };
    let cached = cell.get_or_init(|| {
        let enricher = if use_translation {
            shared
                .translated
                .as_ref()
                .expect("translation enricher available")
        } else {
            &shared.plain
        };
        let input = shared.rom.join(relative);
        let format = resource_format_of(&input).expect("known resource extension");
        let bytes = std::fs::read(&input).expect("client file reads");
        let views = Views {
            effect: None,
            file: Some(relative),
            enricher: Some(enricher),
        };
        let exported =
            document::export_viewed(format, &bytes, shared.build, TextForm::Json, "", &views)
                .expect("enriched document exports");
        let document: Value = serde_json::from_slice(&exported.document).expect("valid JSON");
        collect_keys(&document)
    });
    check(cached);
}
