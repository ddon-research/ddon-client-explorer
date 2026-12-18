//! Stage sector discovery, scheduler placement transforms, auxiliary accounting, and stage
//! light extraction over real client fixtures (stage 100 and stage 301).

use crate::support::ddon_client_fs::FsSource;
use crate::support::{PC, rom};
use ddon_client::Layout;
use ddon_client::container::Cipher;
use ddon_client::deps::ResourceKey;
use ddon_client::index::{ArchiveIndex, SourceName, StageLayouts, stage_tree_with};
use ddon_client::resolve::{ClientArchives, Resolver};
use ddon_export::stage::{
    self, Layer, StageLightKind, extract_scheduler_lights, scheduler_model_units, stage_sectors,
};
use std::path::{Path, PathBuf};

#[test]
fn stage_100_sectors_and_transforms_extract_and_separate_auxiliary() {
    let Some(rom) = rom() else {
        return;
    };
    let native = rom.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let source = FsSource::archives(&rom);
    let native_source = FsSource::folder(&native);
    let cipher = Cipher::pc().expect("the PC key suits Blowfish");
    let mut archives = vec![
        SourceName::Archive("base.arc".to_owned()),
        SourceName::Archive("ui/gui_cmn.arc".to_owned()),
        SourceName::Archive("stage/st0100/st0100.arc".to_owned()),
    ];
    for idx in 0..24 {
        archives.push(SourceName::Archive(format!(
            "stage/st0100/st0100_{idx:02}.arc"
        )));
    }
    let index = ArchiveIndex::build(&source, &archives, &cipher, PC);

    let sectors = stage_sectors(&index, "stage/st0100/st0100.arc");
    assert_eq!(sectors.len(), 24);
    assert_eq!(sectors[0].index, 0);
    assert_eq!(sectors[23].index, 23);

    let ma000 = crate::support::read(rom.join("stage/st0100/st0100_00/scr/fd/sdl/ma000_m00.sdl"))
        .expect("ma000_m00.sdl reads");
    let units = scheduler_model_units(&ma000, Layout::Pc);
    assert_eq!(units.len(), 3);
    assert_eq!(units[0].model_path, "scr\\fd\\model\\ma\\ma000_00_md00");
    assert_eq!(units[1].model_path, "scr\\fd\\model\\ma\\ma000_01_md00");
    assert_ne!(units[1].matrix, units[0].matrix);

    let mut resolved = stage_tree_with(
        ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: None,
        },
        Some(&native_source),
        None,
        100,
        StageLayouts::Skip,
    )
    .expect("stage 100 resolves");

    let sector_names: Vec<String> = sectors.into_iter().map(|s| s.archive).collect();
    let resolver = Resolver {
        native: Some(&native_source),
        archives: Some(ClientArchives {
            index: &index,
            source: &source,
            cipher: &cipher,
            own: Some(&resolved.own),
        }),
        loaded: sector_names,
        ..Resolver::default()
    };
    let planned = stage::plan_with_schedulers(
        &mut resolved.tree,
        &|_| -> stage::LayoutRead<()> { Err(stage::StageError::Skipped("skipped".to_owned())) },
        &|key: &ResourceKey| resolver.lookup(key).bytes.ok(),
    );
    assert!(
        planned
            .drawn
            .keys()
            .any(|(layer, key)| *layer == Layer::Scenery && key.to_string().contains("ma000_01_md00")),
        "sector 00 high-res model placed in Scenery"
    );
    assert!(planned.auxiliary_count() > 0);
    assert!(
        !planned.lights.is_empty(),
        "stage 100 sector light schedulers extracted lights"
    );
    assert!(
        resolved
            .tree
            .walk()
            .iter()
            .all(|placed| !placed.node.not_applied.iter().any(|s| s == stage::NOT_PLACED)),
        "auxiliary nodes must not carry NOT_PLACED"
    );
}

#[test]
fn stage_301_extracts_day_night_point_lights_and_environment_lights() {
    let Some(rom) = rom() else {
        return;
    };
    let rm000_l02 =
        crate::support::read(rom.join("stage/st0301/st0301/scr/rm/rm000/sdl/rm000_l02.sdl"))
            .expect("rm000_l02.sdl reads");
    let house_lights = extract_scheduler_lights(&rm000_l02, Layout::Pc).expect("extracts");
    let point_names: Vec<&str> = house_lights
        .iter()
        .filter(|light| matches!(light.kind, StageLightKind::Point { .. }))
        .map(|light| light.name.as_str())
        .collect();
    assert!(
        point_names.contains(&"DayNightPointLight1")
            && point_names.contains(&"DayNightPointLight6"),
        "missing DayNightPointLight1..6 in {point_names:?}"
    );
    let dn1 = house_lights
        .iter()
        .find(|l| l.name == "DayNightPointLight1")
        .expect("DayNightPointLight1");
    assert!(
        matches!(dn1.kind, StageLightKind::Point { .. }),
        "expected Point light, got {:?}",
        dn1.kind
    );
    if let StageLightKind::Point {
        day_color,
        night_color,
        start,
        end,
        ..
    } = dn1.kind
    {
        assert_ne!(day_color, night_color);
        assert!(end > start && start > 0.0);
    }

    let s_li_cm = crate::support::read(rom.join("stage/st0301/st0301/effect/sdl/li/s_li_cm.sdl"))
        .expect("s_li_cm.sdl reads");
    let env_lights = extract_scheduler_lights(&s_li_cm, Layout::Pc).expect("extracts");
    assert!(
        env_lights
            .iter()
            .any(|l| matches!(l.kind, StageLightKind::Directional { .. })),
        "expected InfiniteLight"
    );
    assert!(
        env_lights
            .iter()
            .any(|l| matches!(l.kind, StageLightKind::Hemisphere { .. })),
        "expected HemiSphereLight"
    );
    assert!(
        env_lights
            .iter()
            .any(|l| matches!(l.kind, StageLightKind::Ambient { .. })),
        "expected AmbientLight"
    );
}
