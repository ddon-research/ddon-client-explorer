//! `map export <stage_or_map_id> [--client <dir>] [--floor <n>] [--markers] [-o <path.png>]`:
//! stitches a floor's `rTexture` map tiles (`rGUIMapSetting`) into a composite PNG image with
//! optional `rMapSpotData` and `rFieldMapData` marker overlays.

use crate::model::lookup::Client;
use crate::{Context, Failure, inputs};
use clap::{Args, Subcommand};
use ddon_client::Layout;
use ddon_client::archive_list::{ArchiveListArray, ArchiveListNode, tag_id};
use ddon_client::container::Cipher;
use ddon_client::core::{JAMCRC, Resource};
use ddon_client::deps::ResourceKey;
use ddon_client::dti::ResPathId;
use ddon_client::enemy;
use ddon_client::enrich::{Enricher, NameKind};
use ddon_client::gui_message::GuiMessage;
use ddon_client::index::{ByteSource, SourceName, stage_infos};
use ddon_client::map::spot::{MapSpotData, MapSpotStageList};
use ddon_client::map::{FieldMapData, GuiMapSetting, MapSetting};
use ddon_client::resolve::{ClientArchives, Resolver};
use ddon_client::stage_info::{Info, StageInfo};
use ddon_export::map_stitch::{
    MapScreen, Marker, MarkerKind, StitchOptions, TILE_SIDE, TileInput, decode_tile_texture,
    floor_count, marker_from_field_point, marker_from_spot, resolve_spot_floor,
    scale_marker_position, setting_res_id, spots_archive, stitch_floor_png, tile_name,
};
use image::RgbaImage;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::PathBuf;

const LAST_VARIANT: u32 = 99;
const TILE_TEXTURE: &str = "RES_ID_MAP00_TEX";
const TILE_POINTS: &str = "RES_ID_MAP00_FMD";
const STAGE_SPOTS: &str = "RES_ID_SPOT_NAME_MSD";
const MAP_SPOT_STAGE_LIST: &str = "ui/gui_cmn/scr/msd/mapSpotStageList";

/// `map`'s subcommands.
#[derive(Subcommand, Debug)]
pub(crate) enum MapCommand {
    /// Stitch a map floor's tiles into a PNG image with optional spot and point markers.
    Export(ExportArgs),
}

/// The arguments of `map export`.
#[derive(Args, Debug)]
pub(crate) struct ExportArgs {
    /// Stage number (`200`, `st0200`) or map name (`lb000_m00`, `field000_m00`).
    target: String,
    #[command(flatten)]
    client: crate::ClientFlag,
    /// Floor index (`mFloorId`) to export (defaults to the first available floor, usually 0).
    #[arg(long)]
    floor: Option<u32>,
    /// Floor variant index to export (defaults to the first available variant, usually 0).
    #[arg(long)]
    variant: Option<u32>,
    /// Draw spot (`rMapSpotData`) and field point (`rFieldMapData`) markers onto the PNG.
    #[arg(long)]
    markers: bool,
    /// Pixel side length per tile cell (defaults to 512).
    #[arg(long)]
    tile_side: Option<u32>,
    /// The layout the client's files are in.
    #[arg(long, default_value = "pc")]
    layout: Layout,
    /// Output PNG file path (defaults to `<map>_floor<n>.png`).
    #[arg(short = 'o', long)]
    out: Option<PathBuf>,
}

pub(crate) fn run(
    command: &MapCommand,
    context: &Context,
    out: &mut impl Write,
) -> Result<(), Failure> {
    match command {
        MapCommand::Export(args) => run_export(args, context, out),
    }
}

#[derive(Clone)]
struct TaggedArchive {
    name: String,
    arc_path: String,
    nodes: Vec<ArchiveListNode>,
}

struct ArchiveLookup<'a> {
    client: &'a Client,
    cipher: &'a Cipher,
    layout: Layout,
    lists: BTreeMap<String, Result<BTreeMap<u32, TaggedArchive>, String>>,
}

impl<'a> ArchiveLookup<'a> {
    const fn new(client: &'a Client, cipher: &'a Cipher, layout: Layout) -> Self {
        Self {
            client,
            cipher,
            layout,
            lists: BTreeMap::new(),
        }
    }

    fn archive(&mut self, name: &str) -> Result<TaggedArchive, String> {
        let tag = tag_id(name);
        let list_path = enemy::list_path(tag);
        if !self.lists.contains_key(&list_path) {
            let loaded = read_archive_list(self.client, self.cipher, self.layout, &list_path);
            self.lists.insert(list_path.clone(), loaded);
        }
        let tags = self
            .lists
            .get(&list_path)
            .ok_or_else(|| format!("missing list cache entry {list_path}"))?
            .as_ref()
            .map_err(|why| format!("{name}: archive list {list_path}: {why}"))?;
        let found = tags
            .get(&tag)
            .ok_or_else(|| format!("{name}: {list_path} holds no tag 0x{tag:08x}"))?;
        Ok(TaggedArchive {
            name: name.to_owned(),
            ..found.clone()
        })
    }

    fn resource_bytes(&self, tagged: &TaggedArchive, res_id: &str) -> Result<Vec<u8>, String> {
        let search = JAMCRC.checksum(res_id.as_bytes());
        let node = tagged
            .nodes
            .iter()
            .find(|node| node.search_id == search)
            .ok_or_else(|| format!("{}: no node for {res_id}", tagged.name))?;
        let holder = self
            .client
            .index
            .holders_of_key(ResPathId(node.res_id))
            .iter()
            .find(|holder| same_archive(self.client.index.archive_of(holder), &tagged.arc_path))
            .ok_or_else(|| {
                format!(
                    "{}: {res_id} (0x{:016x}) is not in {}",
                    tagged.name, node.res_id, tagged.arc_path
                )
            })?;
        self.client
            .index
            .read_entry(holder, &self.client.source, self.cipher)
            .map_err(|error| error.to_string())
    }
}

fn read_archive_list(
    client: &Client,
    cipher: &Cipher,
    layout: Layout,
    list_path: &str,
) -> Result<BTreeMap<u32, TaggedArchive>, String> {
    let resolver = Resolver {
        native: Some(&client.source as &dyn ByteSource),
        archives: Some(ClientArchives {
            index: &client.index,
            source: &client.source,
            cipher,
            own: None,
        }),
        ..Resolver::default()
    };
    let key = ResourceKey::of_class(ArchiveListArray::CLASS, list_path)
        .ok_or_else(|| format!("{} has no DTI id", ArchiveListArray::CLASS))?;
    let bytes = resolver
        .lookup(&key)
        .bytes
        .map_err(|error| error.to_string())?;
    let parsed = ArchiveListArray::read(&bytes, layout).map_err(|error| error.to_string())?;
    let Some(list) = parsed.list() else {
        return Err("archive list version has no layout here".to_owned());
    };
    Ok(list
        .tags
        .iter()
        .filter_map(|tag| {
            let arc_path = list.arc_path(tag)?;
            Some((
                tag.tag_id,
                TaggedArchive {
                    name: String::new(),
                    arc_path: String::from_utf8_lossy(arc_path.as_bytes()).into_owned(),
                    nodes: list.nodes(tag).to_vec(),
                },
            ))
        })
        .collect())
}

fn same_archive(archive: &str, arc_path: &str) -> bool {
    strip_suffix_ci(archive, ".arc")
        .replace('\\', "/")
        .eq_ignore_ascii_case(&strip_suffix_ci(arc_path, ".arc").replace('\\', "/"))
}

fn strip_suffix_ci<'a>(text: &'a str, suffix: &str) -> &'a str {
    let tail = text.len().saturating_sub(suffix.len());
    if text
        .as_bytes()
        .get(tail..)
        .is_some_and(|end| end.eq_ignore_ascii_case(suffix.as_bytes()))
    {
        &text[..tail]
    } else {
        text
    }
}

fn canonical_map_name(name: &str) -> &str {
    match name {
        "fd000_m00" => "field000_m00",
        "sfd000_m00" | "sfd000_m01" | "sfd000_m02" => "sfield000_m00",
        _ => name,
    }
}

fn stage_map_name(info: &Info) -> Option<String> {
    let another = String::from_utf8_lossy(info.another_map_name.as_bytes()).into_owned();
    if !another.is_empty() {
        return Some(another);
    }
    let model = info.model.0.as_ref()?;
    let path = String::from_utf8_lossy(model.path.as_bytes()).into_owned();
    let name = path.rsplit(['\\', '/']).next().unwrap_or(&path);
    (!name.is_empty()).then(|| canonical_map_name(name).to_owned())
}

fn collect_stage_maps(client: &Client, cipher: &Cipher, layout: Layout) -> Vec<(u32, String)> {
    let mut pairs = Vec::new();
    for holder in stage_infos(&client.index) {
        let Ok(bytes) = client.index.read_entry(holder, &client.source, cipher) else {
            continue;
        };
        let Ok(StageInfo::V81(info)) = StageInfo::read(&bytes, layout) else {
            continue;
        };
        let Ok(stage_no) = u32::try_from(info.stage_no) else {
            continue;
        };
        if let Some(name) = stage_map_name(&info) {
            pairs.push((stage_no, name));
        }
    }
    pairs.sort();
    pairs.dedup();
    pairs
}

fn parse_stage_id(target: &str) -> Option<u32> {
    if let Ok(num) = target.parse::<u32>() {
        return Some(num);
    }
    let rest = target
        .strip_prefix("st")
        .or_else(|| target.strip_prefix("ST"))?;
    if rest.is_empty() || !rest.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    rest.parse::<u32>().ok()
}

fn resolve_target(
    target: &str,
    stage_maps: &[(u32, String)],
) -> Result<(String, Vec<u32>), Failure> {
    if let Some(stage_no) = parse_stage_id(target) {
        let map_name = stage_maps
            .iter()
            .find(|(stage, _)| *stage == stage_no)
            .map(|(_, name)| name.clone())
            .ok_or_else(|| {
                Failure::Refused(format!("no stage info with map for stage {stage_no}"))
            })?;
        let mut stages: Vec<u32> = stage_maps
            .iter()
            .filter(|(_, name)| name.eq_ignore_ascii_case(&map_name))
            .map(|(stage, _)| *stage)
            .collect();
        if !stages.contains(&stage_no) {
            stages.push(stage_no);
        }
        return Ok((map_name, stages));
    }
    let target_name = canonical_map_name(target);
    let canonical = stage_maps
        .iter()
        .find(|(_, name)| name.eq_ignore_ascii_case(target_name))
        .map_or_else(|| target_name.to_owned(), |(_, name)| name.clone());
    let stages = stage_maps
        .iter()
        .filter(|(_, name)| name.eq_ignore_ascii_case(&canonical))
        .map(|(stage, _)| *stage)
        .collect();
    Ok((canonical, stages))
}

struct CollectedFloor {
    floor: u32,
    variant: u32,
    tiles: Vec<(u32, u32, RgbaImage)>,
    tile_archives: Vec<TaggedArchive>,
}

fn collect_floor(
    lookup: &mut ArchiveLookup<'_>,
    map_name: &str,
    setting: &MapSetting,
    target_floor: Option<u32>,
    target_variant: Option<u32>,
    layout: Layout,
) -> Result<CollectedFloor, Failure> {
    let total_floors = floor_count(setting).max(1);
    let floors: Vec<u32> = match target_floor {
        Some(floor) => vec![floor],
        None => (0..total_floors).collect(),
    };
    let variants: Vec<u32> = match target_variant {
        Some(variant) => vec![variant],
        None => (0..=LAST_VARIANT).collect(),
    };

    for floor in floors {
        for &variant in &variants {
            if let Some(found) = try_read_floor(lookup, map_name, setting, floor, variant, layout)?
            {
                return Ok(found);
            }
        }
    }
    Err(Failure::Refused(match target_floor {
        Some(floor) => format!("map `{map_name}` has no tiles for floor {floor}"),
        None => format!("map `{map_name}` has no floor tiles in the client archives"),
    }))
}

fn try_read_floor(
    lookup: &mut ArchiveLookup<'_>,
    map_name: &str,
    setting: &MapSetting,
    floor: u32,
    variant: u32,
    layout: Layout,
) -> Result<Option<CollectedFloor>, Failure> {
    let mut tiles = Vec::new();
    let mut tile_archives = Vec::new();
    for row in 0..setting.texture_num_y {
        for column in 0..setting.texture_num_x {
            let name = tile_name(map_name, row, column, floor, variant, setting.use_id_tex.0);
            let Ok(tagged) = lookup.archive(&name) else {
                continue;
            };
            let tex_bytes = lookup
                .resource_bytes(&tagged, TILE_TEXTURE)
                .map_err(Failure::Refused)?;
            let rgba = decode_tile_texture(&tex_bytes, layout)
                .map_err(|error| Failure::Refused(format!("{name}: {error}")))?;
            tiles.push((row, column, rgba));
            tile_archives.push(tagged);
        }
    }
    if tiles.is_empty() {
        return Ok(None);
    }
    Ok(Some(CollectedFloor {
        floor,
        variant,
        tiles,
        tile_archives,
    }))
}

fn collect_markers(
    lookup: &mut ArchiveLookup<'_>,
    map_name: &str,
    setting: &MapSetting,
    collected: &CollectedFloor,
    stages: &[u32],
) -> Vec<Marker> {
    let screen = MapScreen::of_name(map_name);
    let resolver = Resolver {
        native: Some(&lookup.client.source as &dyn ByteSource),
        archives: Some(ClientArchives {
            index: &lookup.client.index,
            source: &lookup.client.source,
            cipher: lookup.cipher,
            own: None,
        }),
        ..Resolver::default()
    };
    let read_msg = |path: &str| -> Option<Vec<u8>> {
        if let Some(loose) = lookup.client.index.loose_file(path)
            && let Ok(bytes) = lookup
                .client
                .source
                .read(&SourceName::Loose(loose.to_owned()))
        {
            return Some(bytes);
        }
        let stripped = path.strip_prefix("ui/gui_cmn/").unwrap_or(path);
        let stripped = stripped.strip_suffix(".gmd").unwrap_or(stripped);
        if let Some(key) = ResourceKey::of_class(GuiMessage::CLASS, stripped)
            && let Ok(bytes) = resolver.lookup(&key).bytes
        {
            return Some(bytes);
        }
        let (_, ext) = path.rsplit_once('.')?;
        let type_id = ddon_client::dti::type_id_of(ext)?;
        let holder = lookup.client.index.find_file(path, type_id)?;
        lookup
            .client
            .index
            .read_entry(holder, &lookup.client.source, lookup.cipher)
            .ok()
    };
    let enricher = Enricher::new(read_msg, None);
    let mut markers = Vec::new();

    for tagged in &collected.tile_archives {
        if let Ok(bytes) = lookup.resource_bytes(tagged, TILE_POINTS)
            && let Ok(FieldMapData::V18(points)) = FieldMapData::read(&bytes, lookup.layout)
        {
            for point in &points.data.0 {
                if screen == MapScreen::Land && !point.disp_wide_map.0 {
                    continue;
                }
                let label = spot_label(
                    &enricher,
                    u32::try_from(point.mess_id).ok(),
                    format!("point {}", point.id),
                );
                markers.push(marker_from_field_point(setting, screen, point, label));
            }
        }
    }

    let allowed_spot_stages =
        spot_stage_filter(lookup.client, &resolver, lookup.cipher, lookup.layout);
    for &stage in stages {
        if allowed_spot_stages
            .as_ref()
            .is_some_and(|allowed| !allowed.contains(&stage))
        {
            continue;
        }
        let arc_name = spots_archive(stage);
        if let Ok(tagged) = lookup.archive(&arc_name)
            && let Ok(bytes) = lookup.resource_bytes(&tagged, STAGE_SPOTS)
            && let Ok(MapSpotData::V0(spots)) = MapSpotData::read(&bytes, lookup.layout)
        {
            for spot in &spots.data.0 {
                if let Some(floor) = resolve_spot_floor(setting, spot)
                    && floor != collected.floor
                {
                    continue;
                }
                let label = spot_label(
                    &enricher,
                    Some(spot.mess_id),
                    format!("spot {}", spot.mess_id),
                );
                markers.push(marker_from_spot(setting, screen, spot, label));
            }
        }
    }
    markers
}

fn spot_stage_filter(
    client: &Client,
    resolver: &Resolver<'_>,
    cipher: &Cipher,
    layout: Layout,
) -> Option<BTreeSet<u32>> {
    let stripped = MAP_SPOT_STAGE_LIST
        .strip_prefix("ui/gui_cmn/")
        .unwrap_or(MAP_SPOT_STAGE_LIST);
    let bytes = ResourceKey::of_class(MapSpotStageList::CLASS, stripped)
        .and_then(|key| resolver.lookup(&key).bytes.ok())
        .or_else(|| {
            let type_id = ddon_client::dti::type_id_of_class(MapSpotStageList::CLASS)?;
            let holder = client.index.find_file(MAP_SPOT_STAGE_LIST, type_id)?;
            client.index.read_entry(holder, &client.source, cipher).ok()
        })?;
    let MapSpotStageList::V0(list) = MapSpotStageList::read(&bytes, layout).ok()? else {
        return None;
    };
    Some(
        list.data
            .0
            .iter()
            .filter_map(|row| u32::try_from(row.stage_no).ok())
            .collect(),
    )
}

fn spot_label<R: Fn(&str) -> Option<Vec<u8>> + Sync>(
    enricher: &Enricher<R>,
    id: Option<u32>,
    fallback: String,
) -> String {
    id.and_then(|value| enricher.message(NameKind::Spot, value))
        .map(|msg| String::from_utf8_lossy(msg.text.as_bytes()).into_owned())
        .filter(|text| !text.is_empty())
        .unwrap_or(fallback)
}

fn read_setting(
    bytes: &[u8],
    layout: Layout,
    map_name: &str,
) -> Result<ddon_client::map::MapSetting, Failure> {
    match GuiMapSetting::read(bytes, layout)
        .map_err(|error| Failure::Refused(format!("{map_name}: {error}")))?
    {
        GuiMapSetting::V6(setting) => Ok(setting),
        GuiMapSetting::V4(v4) => Ok(ddon_client::map::MapSetting {
            center: v4.center,
            floor_base_id: v4.floor_base_id,
            floor_base_size_id: v4.floor_base_size_id,
            texture_num_x: v4.texture_num_x,
            texture_num_y: v4.texture_num_y,
            rect: v4.rect,
            foundation_scale: ddon_client::tbl2::types::F32(1.0),
            offset_pos_x: ddon_client::tbl2::types::F32(0.0),
            offset_pos_y: ddon_client::tbl2::types::F32(0.0),
            use_id_tex: ddon_client::tbl2::types::Bool(false),
            data: v4.data,
        }),
        GuiMapSetting::Unknown { version, .. } => Err(Failure::Refused(format!(
            "{map_name}: map setting version {version} has no layout here"
        ))),
    }
}

fn run_export(args: &ExportArgs, context: &Context, out: &mut impl Write) -> Result<(), Failure> {
    let mut loader = crate::archive_input::InputLoader::new(args.client.as_ref(), None, context);
    let Some((client, cipher)) = loader.client()? else {
        return Err(Failure::Refused(
            "map export requires a client folder (--client or DDON_CLIENT_DIR)".to_owned(),
        ));
    };
    let stage_maps = collect_stage_maps(client, cipher, args.layout);
    let (map_name, stages) = resolve_target(&args.target, &stage_maps)?;

    let mut lookup = ArchiveLookup::new(client, cipher, args.layout);
    let map_archive = lookup.archive(&map_name).map_err(Failure::Refused)?;
    let setting_bytes = lookup
        .resource_bytes(&map_archive, &setting_res_id(&map_name))
        .map_err(Failure::Refused)?;
    let setting = read_setting(&setting_bytes, args.layout, &map_name)?;

    let collected = collect_floor(
        &mut lookup,
        &map_name,
        &setting,
        args.floor,
        args.variant,
        args.layout,
    )?;
    let tile_side = args.tile_side.unwrap_or(TILE_SIDE);
    let mut markers = if args.markers {
        collect_markers(&mut lookup, &map_name, &setting, &collected, &stages)
    } else {
        Vec::new()
    };
    for marker in &mut markers {
        marker.position = scale_marker_position(marker.position, tile_side);
    }

    let options = StitchOptions {
        columns: setting.texture_num_x,
        rows: setting.texture_num_y,
        tile_side,
        ..StitchOptions::new(setting.texture_num_x, setting.texture_num_y)
    };
    let tile_inputs: Vec<TileInput<'_>> = collected
        .tiles
        .iter()
        .map(|(row, column, image)| TileInput {
            row: *row,
            column: *column,
            image,
        })
        .collect();
    let png = stitch_floor_png(&tile_inputs, &options, &markers)
        .map_err(|error| Failure::Refused(error.to_string()))?;

    let out_path = args
        .out
        .clone()
        .unwrap_or_else(|| PathBuf::from(format!("{map_name}_floor{}.png", collected.floor)));
    inputs::write(&out_path, &png).map_err(Failure::Output)?;
    let width = setting.texture_num_x.saturating_mul(tile_side);
    let height = setting.texture_num_y.saturating_mul(tile_side);
    writeln!(out, "wrote\t{}", out_path.display())?;
    writeln!(
        out,
        "map\t{map_name}\tfloor {}\tvariant {}\tsize {width}x{height}\ttiles {}\tmarkers {}",
        collected.floor,
        collected.variant,
        collected.tiles.len(),
        markers.len(),
    )?;
    for marker in &markers {
        let kind = match marker.kind {
            MarkerKind::Spot => "spot",
            MarkerKind::FieldPoint => "point",
        };
        writeln!(
            out,
            "marker\t{kind}\t{:.1}\t{:.1}\t{}",
            marker.position[0], marker.position[1], marker.name
        )?;
    }
    Ok(())
}
