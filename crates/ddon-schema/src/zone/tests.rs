use super::{
    Cells, ExtendedDecay, Grid, Group, LayoutElement, PS4_REFUSED, RegistInfo, Registered, Shape,
    ShapeKind, StaticGridInfo, VERSION, Zone,
};
use crate::core::{FieldTable, Resource};
use crate::xfs::{Bytes, Class, ObjectType, Property, Values, Xfs};
use crate::{Error, Layout, Text};
use rstest::rstest;

/// A graph of one object type with one raw property, its root an instance.
fn graph(value: u8) -> Xfs {
    Xfs {
        minor_version: 1,
        max_object_id: 1,
        reserved: 0,
        objects: vec![ObjectType {
            dti: 0x1234_5678,
            init: true,
            reserved: 0,
            properties: vec![Property {
                name: "mValue".into(),
                kind: 3,
                attr: 0,
                bytes: Bytes::Fixed(1),
                disable: false,
                offset: 0x10,
                count: 1,
                setter: 0,
                setcount: 0,
            }],
        }],
        root: Class::Instance {
            object: 0,
            id: 0,
            properties: vec![Values::Raw {
                count: 1,
                bytes: vec![value],
            }],
        },
    }
}

fn decay() -> ExtendedDecay {
    ExtendedDecay {
        decay_y: 1.5,
        decay_z: -2.0,
        is_enable_extended_decay: 1,
    }
}

/// Every shape type, 0 to 11.
fn shapes() -> Vec<ShapeKind> {
    vec![
        ShapeKind::None,
        ShapeKind::Area {
            height: 3.0,
            bottom: -1.0,
            vertex: [0.25; 16],
            concave_cross_pos: [-0.0; 4],
            flg_convex: 2,
            concave_status: 7,
        },
        ShapeKind::Aabb {
            aabb: [1.0; 8],
            decay: decay(),
        },
        ShapeKind::Obb {
            obb: [2.0; 20],
            decay: decay(),
        },
        ShapeKind::Sphere { sphere: [3.0; 4] },
        ShapeKind::Capsule { capsule: [4.0; 12] },
        ShapeKind::Cylinder {
            cylinder: [5.0; 12],
        },
        ShapeKind::Point { pos: [6.0; 4] },
        ShapeKind::Line {
            line_segment: [7.0; 8],
        },
        ShapeKind::Panel { vertex: [8.0; 16] },
        ShapeKind::Cone {
            height: 1.0,
            top_radius: 2.0,
            pos: [9.0; 4],
            bottom_radius: 3.0,
        },
        ShapeKind::Global,
    ]
}

fn element(kind: ShapeKind, extend: Option<Xfs>) -> LayoutElement {
    LayoutElement {
        priority: -1,
        shape: Shape {
            decay: 0.5,
            is_native_data: 1,
            kind,
        },
        contents_pool_id: 0,
        contents_pool_group_id: -1,
        is_enable: 1,
        index: 3,
        layout_group_index: 4,
        index_of_layout_group: 5,
        unique_id: 6,
        group_id: -7,
        extend,
    }
}

fn grid(cells: Cells) -> Grid {
    Grid {
        bounding_aabb: [-1.0, -1.0, -1.0, 0.0, 1.0, 1.0, 1.0, 0.0],
        grid_num_x: 2,
        grid_num_z: 1,
        cell_mode: 1,
        cells,
    }
}

fn statics() -> Cells {
    let info = StaticGridInfo {
        leaf_num: 1,
        padding: 0xcdcd,
        leaf_start: 0,
    };
    Cells::Static {
        infos: vec![info; 2],
        params: vec![0, 1, 0xffff],
    }
}

fn registered(cells: Cells, count: usize) -> Registered {
    let info = RegistInfo {
        min: [0.0; 3],
        param: 9,
        max: [1.0; 3],
    };
    Registered {
        grid: grid(cells),
        regist_infos: vec![info; count],
    }
}

fn group(layouts: usize, grid: Option<Registered>) -> Group {
    Group {
        index: 0,
        group_id: -1,
        layout_indices: (0..u32::try_from(layouts).expect("small")).collect(),
        global_layout_indices: vec![8],
        grid,
    }
}

fn zone(name: &str, mode: u32) -> Zone {
    Zone {
        broad_phase_mode: mode,
        category_name: Text::from(name),
        category_dti_id: 0x0bef_f9c0,
        category_attribute: 0x117ff,
        contents_list_num: 1,
        contents_pool: graph(1),
        layout_elements: Vec::new(),
        groups: Vec::new(),
        grid: None,
        global_layout_indices: Vec::new(),
        unique_ids: Vec::new(),
    }
}

fn every_shape() -> Zone {
    let mut model = zone("SoundTrigger", 0);
    model.layout_elements = shapes()
        .into_iter()
        .enumerate()
        .map(|(at, kind)| element(kind, (at == 2).then(|| graph(2))))
        .collect();
    model.groups = vec![group(2, None)];
    model.global_layout_indices = vec![0, 1];
    model.unique_ids = vec![0, 0xffff_ffff];
    model
}

fn group_grids() -> Zone {
    let mut model = zone("Area", 1);
    model.layout_elements = vec![element(ShapeKind::Global, None); 2];
    model.groups = vec![
        group(2, Some(registered(statics(), 2))),
        group(
            1,
            Some(registered(Cells::Dynamic(vec![vec![], vec![3, 4]]), 1)),
        ),
        group(0, None),
    ];
    model
}

fn whole_grid() -> Zone {
    let mut model = zone("Whole", 2);
    model.layout_elements = vec![element(ShapeKind::Sphere { sphere: [1.0; 4] }, None); 3];
    model.grid = Some(registered(statics(), 3));
    model
}

#[rstest]
#[case::empty(zone("", 0))]
#[case::every_shape(every_shape())]
#[case::the_longest_name({ let mut model = zone(&"a".repeat(511), 0); model.unique_ids = vec![1]; model })]
#[case::group_grids(group_grids())]
#[case::the_whole_grid(whole_grid())]
#[case::mode_2_without_a_grid({ let mut model = whole_grid(); model.grid = None; model })]
fn a_zone_round_trips_in_the_pc_layout(#[case] model: Zone) {
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(Zone::read(&bytes, Layout::Pc).as_ref(), Ok(&model));
    let json = serde_json::to_string(&model).expect("serializes");
    assert_eq!(
        serde_json::from_str::<Zone>(&json)
            .expect("and back")
            .write(Layout::Pc)
            .as_ref(),
        Ok(&bytes)
    );
    assert_eq!(model.write(Layout::Ps4), Err(PS4_REFUSED));
    assert_eq!(Zone::read(&bytes, Layout::Ps4), Err(PS4_REFUSED));
}

#[test]
fn the_field_table_names_each_part() {
    let rows = Zone::field_table(Layout::Pc);
    for record in [
        "rZone",
        "cMemoryHeader",
        "cGroupManager",
        "cLayoutElement",
        "ShapeInfoArea",
        "cGridCollision",
        "cGridCollisionRegistInfo",
    ] {
        assert!(rows.iter().any(|row| row.record == record), "{record}");
    }
}

/// The byte where the memory header of `zone("Zone", mode)` starts.
const HEADER: usize = 0x10 + 4 + 8;

#[rstest]
#[case::empty(|_: Vec<u8>| vec![], Error::Truncated { what: "DATA_MAGIC", at: 0 })]
#[case::another_version(
    |mut b: Vec<u8>| { b[4] = 0; b },
    Error::Unexpected { what: "DATA_VERSION", at: 4, found: u64::from(VERSION & !0xff), expected: VERSION.into() }
)]
#[case::a_name_past_the_buffer(
    |mut b: Vec<u8>| { b[0xc..0x10].copy_from_slice(&512u32.to_le_bytes()); b },
    Error::Invalid { what: "the category name", why: "it does not fit the load's 512-byte buffer with its NUL" }
)]
#[case::a_name_past_the_file(
    |mut b: Vec<u8>| { b[0xc..0x10].copy_from_slice(&511u32.to_le_bytes()); b },
    Error::Truncated { what: "the category name", at: 0x10 }
)]
#[case::a_byte_after_the_tables(
    |mut b: Vec<u8>| { b.push(0); b },
    Error::Trailing { at: 0x128, count: 1 }
)]
#[case::a_shape_type_past_global(
    |mut b: Vec<u8>| { b[HEADER + 4] = 12; b },
    Error::Invalid { what: "mShapeType", why: "the load allocates no shape for it; no file was seen with one" }
)]
#[case::a_cell_count_the_grid_does_not_have(
    |mut b: Vec<u8>| { b[HEADER + 4 + 4 + 4 + 12 + 4] = 3; b },
    Error::Unexpected { what: "mGridCellNum", at: HEADER + 4 + 4 + 4 + 12 + 4, found: 3, expected: 2 }
)]
fn a_malformed_zone_is_refused(#[case] spoil: fn(Vec<u8>) -> Vec<u8>, #[case] expected: Error) {
    let mut model = whole_grid();
    model.category_name = Text::from("Zone");
    model.layout_elements.truncate(1);
    model.grid = Some(registered(statics(), 1));
    let bytes = model.write(Layout::Pc).expect("writes");
    assert_eq!(Zone::read(&spoil(bytes), Layout::Pc), Err(expected));
}

#[rstest]
#[case::a_name_the_buffer_cannot_hold(
    { let mut model = zone(&"a".repeat(512), 0); model.unique_ids = vec![]; model },
    Error::Overflow { what: "the category name" }
)]
#[case::a_group_grid_without_mode_1(
    { let mut model = group_grids(); model.broad_phase_mode = 0; model },
    Error::Invalid { what: "a group's grid", why: "the load reads one only with broad-phase mode 1 and cells" }
)]
#[case::a_whole_grid_of_no_cells(
    { let mut model = zone("Whole", 2); model.grid = Some(Registered { grid: Grid { grid_num_x: 0, ..grid(Cells::Dynamic(Vec::new())) }, regist_infos: Vec::new() }); model },
    Error::Invalid { what: "the zone's grid", why: "the load reads one only with broad-phase mode 2 and cells" }
)]
#[case::a_whole_grid_without_mode_2(
    { let mut model = whole_grid(); model.broad_phase_mode = 1; model },
    Error::Invalid { what: "the zone's grid", why: "the load reads one only with broad-phase mode 2 and cells" }
)]
#[case::register_infos_short_of_the_elements(
    { let mut model = whole_grid(); model.layout_elements.pop(); model },
    Error::Invalid { what: "a grid's register infos", why: "there is not one per layout element the grid covers" }
)]
#[case::static_infos_short_of_the_cells(
    { let mut model = whole_grid(); model.grid = Some(Registered { grid: Grid { grid_num_x: 3, ..grid(statics()) }, regist_infos: vec![] }); model.layout_elements.clear(); model },
    Error::Invalid { what: "a grid's StaticGridInfos", why: "there is not one per cell" }
)]
#[case::a_u16_parameter_past_its_width(
    { let mut model = whole_grid(); model.grid = Some(registered(Cells::Dynamic(vec![vec![0x1_0000], vec![]]), 3)); model },
    Error::Overflow { what: "a grid parameter of cell mode 1" }
)]
#[case::a_cell_mode_with_no_width(
    { let mut model = whole_grid(); model.grid = Some(Registered { grid: Grid { cell_mode: 2, ..grid(statics()) }, regist_infos: vec![] }); model.layout_elements.clear(); model },
    Error::Invalid { what: "mCellMode", why: "the load reads the parameters of a cell mode other than 0 or 1 by no width" }
)]
fn a_zone_the_load_could_not_read_is_not_written(#[case] model: Zone, #[case] expected: Error) {
    assert_eq!(model.write(Layout::Pc), Err(expected));
}
