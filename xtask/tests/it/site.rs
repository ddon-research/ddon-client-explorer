//! `cargo xtask site`: the draw.io pairs, the internals, the glossary's hovers and the links
//! into the client data site, each over sources written here.

use rstest::rstest;
use xtask::site::drawio::{self, Palette};
use xtask::site::{Source, check, glossary, internals, links};

const CSS: &str = ":root {\n  --ddon-data-fill: #fef3c7; --ddon-data-stroke: #b45309; --ddon-data-text: #451a03;\n  --ddon-host-fill: #fce7f3; --ddon-host-stroke: #be185d;\n}\n[data-md-color-scheme=\"slate\"] {\n  --ddon-data-fill: #451a03; --ddon-data-stroke: #fbbf24; --ddon-data-text: #fef3c7;\n  --ddon-host-fill: #500724; --ddon-host-stroke: #f472b6;\n}\n";
const DATA: &str =
    "fillColor=light-dark(#fef3c7, #451a03);strokeColor=light-dark(#b45309, #fbbf24);";
const HOST: &str = "fillColor=light-dark(#fce7f3, #500724);";

/// A one-page source whose cells after the layer are `cells`.
fn source(cells: &str) -> String {
    format!(
        "<mxfile><diagram id=\"d\" name=\"D\"><mxGraphModel><root><mxCell id=\"0\"/>\
         <mxCell id=\"1\" parent=\"0\"/>{cells}</root></mxGraphModel></diagram></mxfile>"
    )
}

fn vertex(id: &str, style: &str) -> String {
    format!(
        "<mxCell id=\"{id}\" value=\"{id}\" style=\"{style}\" vertex=\"1\" parent=\"1\">\
         <mxGeometry x=\"0\" y=\"0\" width=\"10\" height=\"10\" as=\"geometry\"/></mxCell>"
    )
}

#[rstest]
#[case::one_category_clean(&vertex("a", DATA), "")]
#[case::outside_the_palette(&vertex("a", "fillColor=#ff0000;"), "outside the palette")]
#[case::gradient(&vertex("a", "gradientColor=#ffffff;"), "a gradient")]
#[case::sketch(&vertex("a", "sketch=1;"), "hand-drawn")]
#[case::two_categories_no_legend(&(vertex("a", DATA) + &vertex("b", HOST)), "no legend")]
#[case::dashed_no_legend(&vertex("a", "dashed=1;"), "dashed lines")]
#[case::two_categories_with_legend(&(vertex("a", DATA) + &vertex("b", HOST) + &vertex("legend", "") + "<mxCell id=\"k\" value=\"k\" vertex=\"1\" parent=\"legend\"><mxGeometry as=\"geometry\"/></mxCell>"), "")]
#[case::edge_to_nothing(
    "<mxCell id=\"e\" edge=\"1\" parent=\"1\" source=\"x\" target=\"y\"><mxGeometry as=\"geometry\"/></mxCell>",
    "is no cell"
)]
#[case::edge_without_ends(
    "<mxCell id=\"e\" edge=\"1\" parent=\"1\"><mxGeometry as=\"geometry\"/></mxCell>",
    "no source and no sourcePoint"
)]
#[case::neither_vertex_nor_edge(
    "<mxCell id=\"n\" parent=\"1\"><mxGeometry as=\"geometry\"/></mxCell>",
    "exactly one of"
)]
#[case::no_geometry("<mxCell id=\"n\" vertex=\"1\" parent=\"1\"/>", "no <mxGeometry")]
#[case::unknown_parent(
    "<mxCell id=\"n\" vertex=\"1\" parent=\"zz\"><mxGeometry as=\"geometry\"/></mxCell>",
    "is no cell"
)]
#[case::colour_in_label(
    "<mxCell id=\"n\" value=\"&lt;font color=&quot;#f00&quot;&gt;x\" vertex=\"1\" parent=\"1\"><mxGeometry as=\"geometry\"/></mxCell>",
    "fixed colour"
)]
fn a_source_is_checked_against_the_palette(#[case] cells: &str, #[case] expected: &str) {
    let found = drawio::source_findings(&source(cells), &Palette::of_css(CSS));
    if expected.is_empty() {
        assert_eq!(found, Vec::<String>::new());
    } else {
        assert!(
            found.iter().any(|finding| finding.contains(expected)),
            "{expected:?} not in {found:?}"
        );
    }
}

#[rstest]
#[case::not_xml("<mxfile", "not well-formed")]
#[case::other_root("<svg/>", "not <mxfile>")]
#[case::no_page("<mxfile/>", "no <diagram>")]
#[case::compressed(
    "<mxfile><diagram id=\"d\" name=\"D\">eJzz</diagram></mxfile>",
    "compressed"
)]
#[case::theme(
    "<mxfile><diagram id=\"d\" name=\"D\"><mxGraphModel style=\"dark\"><root><mxCell id=\"0\"/><mxCell id=\"1\" parent=\"0\"/></root></mxGraphModel></diagram></mxfile>",
    "page theme"
)]
#[case::no_layer(
    "<mxfile><diagram id=\"d\" name=\"D\"><mxGraphModel><root><mxCell id=\"0\"/></root></mxGraphModel></diagram></mxfile>",
    "no layer"
)]
fn a_malformed_source_is_refused(#[case] text: &str, #[case] expected: &str) {
    let found = drawio::source_findings(text, &Palette::of_css(CSS));
    assert!(
        found.iter().any(|finding| finding.contains(expected)),
        "{expected:?} not in {found:?}"
    );
}

#[test]
fn the_palette_pairs_each_category_light_and_dark() {
    let palette = Palette::of_css(CSS);
    assert_eq!(palette.categories(), 2);
    assert_eq!(palette.pairs.len(), 5);
}

#[rstest]
#[case::fresh(
    true,
    "<svg xmlns=\"http://www.w3.org/2000/svg\" id=\"ge-svg-r\"/>",
    ""
)]
#[case::unstamped(
    false,
    "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    "no data-source-sha256"
)]
#[case::embedded_source(
    true,
    "<svg xmlns=\"http://www.w3.org/2000/svg\" content=\"x\"/>",
    "embeds its source"
)]
#[case::image(
    true,
    "<svg xmlns=\"http://www.w3.org/2000/svg\"><image/></svg>",
    "an <image>"
)]
#[case::data_uri(
    true,
    "<svg xmlns=\"http://www.w3.org/2000/svg\"><a href=\"data:image/png;x\"/></svg>",
    "data:"
)]
#[case::other_root(true, "<html/>", "not <svg>")]
fn an_export_is_light_and_fresh(#[case] stamped: bool, #[case] svg: &str, #[case] expected: &str) {
    let hash = drawio::source_sha256(b"<mxfile/>\r\n");
    let svg = if stamped {
        drawio::stamp(svg.replace("/>", " />").as_str(), &hash).unwrap_or_else(|| svg.to_owned())
    } else {
        svg.to_owned()
    };
    let found = drawio::svg_findings(svg.as_bytes(), &hash);
    if expected.is_empty() {
        assert_eq!(found, Vec::<String>::new());
    } else {
        assert!(
            found.iter().any(|finding| finding.contains(expected)),
            "{expected:?} not in {found:?}"
        );
    }
}

#[test]
fn a_stamp_is_the_same_bytes_for_one_source() {
    let hash = drawio::source_sha256(b"a\r\nb");
    assert_eq!(hash, drawio::source_sha256(b"a\nb"));
    let one = drawio::stamp(
        "<svg id=\"ge-svg-AAAA\" x=\"1\"><g id=\"ge-svg-AAAA-1\"/></svg>",
        &hash,
    );
    let two = drawio::stamp(
        "<svg id=\"ge-svg-BBBB\" x=\"1\"><g id=\"ge-svg-BBBB-1\"/></svg>",
        &hash,
    );
    assert_eq!(one, two);
    let restamped = one.as_deref().and_then(|svg| drawio::stamp(svg, &hash));
    assert_eq!(restamped, one);
}

fn file(path: &str, text: &str) -> Source {
    Source {
        path: path.to_owned(),
        bytes: text.as_bytes().to_vec(),
    }
}

#[rstest]
#[case::paired_and_embedded(true, true, true, "")]
#[case::no_export(true, false, true, "no d.svg beside it")]
#[case::no_source(false, true, true, "no d.drawio beside it")]
#[case::not_embedded(true, true, false, "no page embeds it")]
fn a_pair_is_checked_whole(
    #[case] with_source: bool,
    #[case] with_svg: bool,
    #[case] embedded: bool,
    #[case] expected: &str,
) {
    let text = source(&vertex("a", DATA));
    let svg = drawio::stamp(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" />",
        &drawio::source_sha256(text.as_bytes()),
    )
    .unwrap_or_default();
    let mut sources = vec![file(drawio::PALETTE, CSS)];
    if with_source {
        sources.push(file("docs/diagrams/d.drawio", &text));
    }
    if with_svg {
        sources.push(file("docs/diagrams/d.svg", &svg));
    }
    let page = if embedded {
        "![D](../diagrams/d.svg)"
    } else {
        "text"
    };
    sources.push(file("docs/index.md", page));
    let report = check(&sources, None);
    if expected.is_empty() {
        assert_eq!(report.findings, Vec::<String>::new());
    } else {
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.contains(expected)),
            "{expected:?} not in {:?}",
            report.findings
        );
    }
}

#[test]
fn a_source_outside_the_diagrams_folder_is_refused() {
    let report = check(&[file("docs/manual/d.drawio", &source(""))], None);
    assert!(report.findings[0].contains("outside docs/diagrams/"));
}

#[rstest]
#[case::clean("The archive holds entries, UTF-8 text and SHA-256 hashes.", 0)]
#[case::backlog_id("Fixed in B1234.", 1)]
#[case::package_id("The EDIT-MATERIAL-2 work.", 1)]
#[case::plan("See plan-DOCS-1.", 1)]
#[case::date("As of 2026-12-07.", 1)]
#[case::planning_path("specs/037-client-explorer/tasks.md", 1)]
#[case::standard_names("CRC-32, UTF-16, ISO-8601 and BC1-7.", 0)]
fn a_page_names_no_internal(#[case] text: &str, #[case] count: usize) {
    assert_eq!(internals::findings("docs/x.md", text).len(), count);
}

const GLOSSARY: &str = "# Glossary\n\n| Term | Meaning |\n| --- | --- |\n\
| <a id=\"archive\"></a>Archive | a file that holds [entries](#entry), each compressed. More text here |\n\
| <a id=\"entry\"></a>Entry, archive entry (in an archive) | one file inside an `archive` |\n\
| <a id=\"ddon-client\"></a>`ddon-client` | the library crate |\n\
| <a id=\"tbl\"></a>Entry | a second meaning |\n";

#[rstest]
#[case::name_and_plural("*[Archive]: a file that holds entries, each compressed")]
#[case::flipped_case("*[archives]: a file that holds entries, each compressed")]
#[case::second_name("*[archive entry]: one file inside an archive")]
fn the_glossary_gives_each_form_its_hover(#[case] line: &str) {
    let written = glossary::abbreviations(GLOSSARY).expect("the glossary has rows");
    assert!(
        written.text.lines().any(|found| found == line),
        "{line:?} not in {}",
        written.text
    );
    assert_eq!(written.terms, 4);
}

#[rstest]
#[case::claimed_twice("*[Entry]:")]
#[case::code_name("ddon-client")]
fn the_glossary_leaves_out_what_it_cannot_say_once(#[case] fragment: &str) {
    let written = glossary::abbreviations(GLOSSARY).expect("the glossary has rows");
    assert!(
        !written.text.contains(fragment),
        "{fragment:?} in {}",
        written.text
    );
}

#[test]
fn a_glossary_without_rows_is_refused() {
    assert!(glossary::abbreviations("# Glossary\n").is_err());
}

#[rstest]
#[case::a_page("reference/formats/archive/", 0)]
#[case::a_folder_index("reference/resource-classes/", 0)]
#[case::with_an_anchor("reference/formats/archive/#the-table", 0)]
#[case::the_home("", 0)]
#[case::a_missing_page("reference/formats/arc/", 1)]
fn a_link_into_the_data_site_names_a_page(#[case] address: &str, #[case] count: usize) {
    let pages = vec![(
        "docs/x.md".to_owned(),
        format!("[a]({}{address})", links::DATA_SITE),
    )];
    let known = [
        "index.md",
        "reference/formats/archive.md",
        "reference/resource-classes/index.md",
    ]
    .map(str::to_owned);
    assert_eq!(links::findings(&pages, &known).len(), count);
    assert_eq!(links::count(&pages), 1);
}

#[test]
fn without_the_data_docs_the_links_are_unavailable() {
    let report = check(&[file("docs/index.md", "home")], None);
    assert!(report.lines.iter().any(|line| line.contains("unavailable")));
}
