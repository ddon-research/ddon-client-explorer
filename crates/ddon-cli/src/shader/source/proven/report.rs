//! JSON serialization and tab-separated summary reporting for `shader programs --proven`.

use super::super::super::disasm::Disassembler;
use super::super::super::hlsl::{CanonicalEntry, CanonicalKind, SemanticEntry, Verdict};
use super::super::cause_of;
use crate::Failure;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

/// Maximum rows printed per breakdown or A/B slice in the stdout summary.
const TOP_SLICE_ROWS: usize = 16;
const TOP_DIAG_ROWS: usize = 12;

/// One refusal encountered while mapping hits or generating HLSL under `--proven`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct ProvenRefusal {
    pub(super) kind: &'static str,
    pub(super) stage: &'static str,
    pub(super) technique_pass: String,
    pub(super) detail: String,
}

/// One deduplicated `(stage, program_index, hlsl_sha256)` verification target in `proven.json`.
#[derive(Debug, Serialize)]
pub(super) struct ProvenTargetEntry {
    pub(super) program_index: usize,
    pub(super) stage: &'static str,
    pub(super) file: String,
    pub(super) entry: String,
    pub(super) hlsl_sha256: String,
    pub(super) verdict: Verdict,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) semantic: Option<SemanticEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) canonical: Option<CanonicalEntry>,
    pub(super) hit_count: usize,
    pub(super) request_count: usize,
    pub(super) sample_request_ids: Vec<String>,
    pub(super) shader_indices: Vec<usize>,
    pub(super) playouts: Vec<u64>,
    pub(super) technique_passes: Vec<String>,
    pub(super) encode_targets: Vec<u32>,
    pub(super) layouts: Vec<[u32; 4]>,
    pub(super) reached_by_materials: Option<bool>,
}

/// Top-level `proven.json` document.
#[derive(Debug, Serialize)]
pub(super) struct ProvenReport {
    pub(super) tier: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) binding_mode: Option<&'static str>,
    pub(super) total_requests: usize,
    pub(super) enumerated_requests: usize,
    pub(super) enumerated_hits: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) material_reached_requests: Option<usize>,
    pub(super) unique_hlsl_generated: usize,
    pub(super) hlsl_refused: usize,
    pub(super) invalid_program_refs: usize,
    pub(super) by_encode_targets: BTreeMap<String, SliceStats>,
    pub(super) by_layouts: BTreeMap<String, SliceStats>,
    pub(super) by_playout: BTreeMap<String, SliceStats>,
    pub(super) by_technique_pass: BTreeMap<String, SliceStats>,
    pub(super) targets: Vec<ProvenTargetEntry>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) refusals: Vec<ProvenRefusal>,
}

/// Exact per-slice hit counts recorded for one target before aggregation.
pub(super) struct TargetSliceHits {
    pub(super) encode_targets: BTreeMap<u32, usize>,
    pub(super) layouts: BTreeMap<[u32; 4], usize>,
    pub(super) playouts: BTreeMap<u64, usize>,
    pub(super) technique_passes: BTreeMap<String, usize>,
}

/// Aggregated per-slice verification statistics across all four partitions.
pub(super) struct SliceBreakdown {
    encode_targets: BTreeMap<u32, SliceStats>,
    layouts: BTreeMap<[u32; 4], SliceStats>,
    playouts: BTreeMap<u64, SliceStats>,
    technique_passes: BTreeMap<String, SliceStats>,
}

impl SliceBreakdown {
    pub(super) fn from_evaluated(evaluated: &[(ProvenTargetEntry, TargetSliceHits)]) -> Self {
        let mut encode_targets: BTreeMap<u32, SliceStats> = BTreeMap::new();
        let mut layouts: BTreeMap<[u32; 4], SliceStats> = BTreeMap::new();
        let mut playouts: BTreeMap<u64, SliceStats> = BTreeMap::new();
        let mut technique_passes: BTreeMap<String, SliceStats> = BTreeMap::new();

        for (target, slice_hits) in evaluated {
            for (&et, &hits) in &slice_hits.encode_targets {
                encode_targets.entry(et).or_default().record(target, hits);
            }
            for (&layout, &hits) in &slice_hits.layouts {
                layouts.entry(layout).or_default().record(target, hits);
            }
            for (&playout, &hits) in &slice_hits.playouts {
                playouts.entry(playout).or_default().record(target, hits);
            }
            for (tp, &hits) in &slice_hits.technique_passes {
                technique_passes
                    .entry(tp.clone())
                    .or_default()
                    .record(target, hits);
            }
        }

        Self {
            encode_targets,
            layouts,
            playouts,
            technique_passes,
        }
    }

    pub(super) fn json_encode_targets(&self) -> BTreeMap<String, SliceStats> {
        self.encode_targets
            .iter()
            .map(|(et, stats)| (format!("0x{et:08x}"), stats.clone()))
            .collect()
    }

    pub(super) fn json_layouts(&self) -> BTreeMap<String, SliceStats> {
        self.layouts
            .iter()
            .map(|(l, stats)| (format_layout(l), stats.clone()))
            .collect()
    }

    pub(super) fn json_playout(&self) -> BTreeMap<String, SliceStats> {
        self.playouts
            .iter()
            .map(|(p, stats)| (p.to_string(), stats.clone()))
            .collect()
    }

    pub(super) fn json_technique_pass(&self) -> BTreeMap<String, SliceStats> {
        self.technique_passes.clone()
    }
}

fn format_layout(l: &[u32; 4]) -> String {
    format!(
        "[0x{:08x},0x{:08x},0x{:08x},0x{:08x}]",
        l[0], l[1], l[2], l[3]
    )
}

#[derive(Clone, Debug, Default, Serialize)]
pub(super) struct SliceStats {
    pub(super) targets: usize,
    pub(super) vs_targets: usize,
    pub(super) ps_targets: usize,
    pub(super) hits: usize,
    pub(super) l4_ident: usize,
    pub(super) l2_equiv: usize,
    pub(super) l3_canon_eq: usize,
    pub(super) abi_diff: usize,
    pub(super) body_differs: usize,
    pub(super) compile_failed: usize,
    #[serde(skip)]
    instr_delta_sum: isize,
    #[serde(skip)]
    canonical_count: usize,
}

impl SliceStats {
    fn record(&mut self, target: &ProvenTargetEntry, slice_hits: usize) {
        self.targets += 1;
        match target.stage {
            "vs" => self.vs_targets += 1,
            "ps" => self.ps_targets += 1,
            _ => {}
        }
        self.hits += slice_hits;
        match &target.verdict {
            Verdict::ByteIdentical | Verdict::InstructionIdentical => self.l4_ident += 1,
            Verdict::CompileFailed(_) => self.compile_failed += 1,
            Verdict::Refused(_) | Verdict::Unavailable(_) | Verdict::Differs { .. } => {}
        }
        if let Some(SemanticEntry::Equivalent { .. }) = &target.semantic {
            self.l2_equiv += 1;
        }
        if let Some(canon) = &target.canonical {
            self.canonical_count += 1;
            self.instr_delta_sum += canon.instr_delta;
            if !canon.abi_diffs.is_empty() {
                self.abi_diff += 1;
            }
            match canon.verdict {
                CanonicalKind::ByteIdentical
                | CanonicalKind::InstructionIdentical
                | CanonicalKind::DefLayoutOnly
                | CanonicalKind::CanonicalEquivalent => {
                    self.l3_canon_eq += 1;
                }
                CanonicalKind::BodyDiffers => {
                    self.body_differs += 1;
                }
                CanonicalKind::AbiDiff => {}
            }
        }
    }

    fn avg_instr_delta(&self) -> f64 {
        if self.canonical_count == 0 {
            return 0.0;
        }
        let sum = f64::from(i32::try_from(self.instr_delta_sum).unwrap_or(i32::MAX));
        let count = f64::from(u32::try_from(self.canonical_count).unwrap_or(u32::MAX));
        sum / count
    }
}

#[derive(Default)]
struct StageStats {
    targets: usize,
    hits: usize,
    requests: usize,
    l4_counts: BTreeMap<&'static str, usize>,
    l2_counts: BTreeMap<&'static str, usize>,
    l3_counts: BTreeMap<&'static str, usize>,
    abi_diff_targets: usize,
    canonical_count: usize,
    instr_delta_sum: isize,
}

impl StageStats {
    fn record(&mut self, target: &ProvenTargetEntry) {
        self.targets += 1;
        self.hits += target.hit_count;
        self.requests += target.request_count;
        let (l4_label, _) = target.verdict.class();
        *self.l4_counts.entry(l4_label).or_default() += 1;
        if let Some(sem) = &target.semantic {
            let l2_label = match sem {
                SemanticEntry::Equivalent { .. } => "semantic-equivalent",
                SemanticEntry::Diverged { .. } => "semantic-diverged",
                SemanticEntry::Error { .. } => "semantic-error",
            };
            *self.l2_counts.entry(l2_label).or_default() += 1;
        }
        if let Some(canon) = &target.canonical {
            self.canonical_count += 1;
            self.instr_delta_sum += canon.instr_delta;
            if !canon.abi_diffs.is_empty() {
                self.abi_diff_targets += 1;
            }
            *self.l3_counts.entry(canon.verdict.label()).or_default() += 1;
        }
    }

    fn avg_instr_delta(&self) -> f64 {
        if self.canonical_count == 0 {
            return 0.0;
        }
        let sum = f64::from(i32::try_from(self.instr_delta_sum).unwrap_or(i32::MAX));
        let count = f64::from(u32::try_from(self.canonical_count).unwrap_or(u32::MAX));
        sum / count
    }
}

/// Writes the tab-separated summary of `report` to `out`.
pub(super) fn write_summary(
    out: &mut impl Write,
    report: &ProvenReport,
    slices: &SliceBreakdown,
    fxc: &Disassembler,
    json_path: &Path,
) -> Result<(), Failure> {
    writeln!(
        out,
        "enumerated-requests\t{}\tof\t{}",
        report.enumerated_requests, report.total_requests
    )?;
    writeln!(out, "enumerated-hits\t{}", report.enumerated_hits)?;
    if let Some(reached) = report.material_reached_requests {
        writeln!(out, "material-reached-requests\t{reached}")?;
    }
    writeln!(out, "unique-hlsl\t{}", report.unique_hlsl_generated)?;
    writeln!(out, "hlsl-refused\t{}", report.hlsl_refused)?;
    writeln!(out, "invalid-program-refs\t{}", report.invalid_program_refs)?;
    if let Some(mode) = report.binding_mode {
        writeln!(out, "binding-mode\t{mode}")?;
    }
    writeln!(out, "targets\t{}", report.targets.len())?;

    if let Disassembler::Unavailable(why) = fxc {
        writeln!(out, "compile unavailable: {why}")?;
    }

    if report.material_reached_requests.is_some() {
        let reached_targets = report
            .targets
            .iter()
            .filter(|t| t.reached_by_materials == Some(true))
            .count();
        let unreached_targets = report
            .targets
            .iter()
            .filter(|t| t.reached_by_materials == Some(false))
            .count();
        writeln!(out, "reached-by-materials\t{reached_targets}")?;
        writeln!(out, "not-reached-by-materials\t{unreached_targets}")?;
    }

    write_stage_breakdown(out, &report.targets)?;
    write_diagnostic_tops(out, &report.targets)?;
    write_slices(out, slices)?;

    writeln!(out, "wrote {}", json_path.display())?;
    Ok(())
}

fn write_stage_breakdown(
    out: &mut impl Write,
    targets: &[ProvenTargetEntry],
) -> Result<(), Failure> {
    let mut by_stage: BTreeMap<&'static str, StageStats> = BTreeMap::new();
    for target in targets {
        by_stage.entry(target.stage).or_default().record(target);
    }
    for stage in ["vs", "ps"] {
        let Some(stats) = by_stage.get(stage) else {
            continue;
        };
        writeln!(
            out,
            "stage\t{stage}\ttargets={}\thits={}\trequests={}",
            stats.targets, stats.hits, stats.requests
        )?;
        for (label, count) in &stats.l4_counts {
            writeln!(out, "stage\t{stage}\tl4\t{label}\t{count}")?;
        }
        for (label, count) in &stats.l2_counts {
            writeln!(out, "stage\t{stage}\tl2\t{label}\t{count}")?;
        }
        if stats.canonical_count > 0 {
            writeln!(
                out,
                "stage\t{stage}\tl1\tabi-diff\t{}",
                stats.abi_diff_targets
            )?;
            for (label, count) in &stats.l3_counts {
                writeln!(out, "stage\t{stage}\tl3\t{label}\t{count}")?;
            }
            writeln!(
                out,
                "stage\t{stage}\tl3\tinstr-delta\ttotal={}\tavg={:.2}",
                stats.instr_delta_sum,
                stats.avg_instr_delta()
            )?;
        }
    }
    Ok(())
}

fn write_diagnostic_tops(
    out: &mut impl Write,
    targets: &[ProvenTargetEntry],
) -> Result<(), Failure> {
    let mut body_buckets: BTreeMap<String, usize> = BTreeMap::new();
    let mut abi_diffs: BTreeMap<String, usize> = BTreeMap::new();
    let mut compile_causes: BTreeMap<String, (usize, String)> = BTreeMap::new();

    for target in targets {
        if let Verdict::CompileFailed(error) = &target.verdict {
            let entry = compile_causes.entry(cause_of(error)).or_default();
            entry.0 += 1;
            if entry.1.is_empty() {
                entry.1 = format!("{} ({}): {error}", target.file, target.entry);
            }
        }
        if let Some(canon) = &target.canonical {
            for (bucket, count) in &canon.body_buckets {
                *body_buckets.entry(bucket.clone()).or_default() += count;
            }
            let unique_abi: BTreeSet<&str> = canon.abi_diffs.iter().map(String::as_str).collect();
            for diff in unique_abi {
                *abi_diffs.entry(diff.to_owned()).or_default() += 1;
            }
        }
    }

    let mut ranked_buckets: Vec<_> = body_buckets.into_iter().collect();
    ranked_buckets.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (bucket, count) in ranked_buckets.into_iter().take(TOP_DIAG_ROWS) {
        writeln!(out, "body-bucket\t{bucket}\t{count}")?;
    }

    let mut ranked_abi: Vec<_> = abi_diffs.into_iter().collect();
    ranked_abi.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    for (diff, count) in ranked_abi.into_iter().take(TOP_DIAG_ROWS) {
        writeln!(out, "abi-diff\t{diff}\t{count}")?;
    }

    let mut ranked_fail: Vec<_> = compile_causes.into_iter().collect();
    ranked_fail.sort_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(&b.0)));
    for (cause, (count, first)) in ranked_fail.into_iter().take(TOP_DIAG_ROWS) {
        writeln!(out, "compile-failed\t{cause}\t{count}\t{first}")?;
    }
    Ok(())
}

fn write_slices(out: &mut impl Write, slices: &SliceBreakdown) -> Result<(), Failure> {
    write_slice_table(out, "by-encode-targets", &slices.encode_targets, |et| {
        format!("0x{et:x}")
    })?;
    write_slice_table(out, "by-layouts", &slices.layouts, format_layout)?;
    write_slice_table(
        out,
        "by-playout",
        &slices.playouts,
        std::string::ToString::to_string,
    )?;
    write_slice_table(out, "by-technique-pass", &slices.technique_passes, |tp| {
        tp.clone()
    })?;
    Ok(())
}

fn write_slice_table<K: Ord>(
    out: &mut impl Write,
    prefix: &str,
    map: &BTreeMap<K, SliceStats>,
    fmt_key: impl Fn(&K) -> String,
) -> Result<(), Failure> {
    let mut rows: Vec<(&K, &SliceStats)> = map.iter().collect();
    rows.sort_by(|a, b| b.1.targets.cmp(&a.1.targets).then_with(|| a.0.cmp(b.0)));
    for (key, stats) in rows.into_iter().take(TOP_SLICE_ROWS) {
        writeln!(
            out,
            "{prefix}\t{}\ttargets={}\tvs={}\tps={}\thits={}\tident={}\tl2_eq={}\tl3_eq={}\tabi_diff={}\tbody_diff={}\tfail={}\tavg_instr_delta={:.2}",
            fmt_key(key),
            stats.targets,
            stats.vs_targets,
            stats.ps_targets,
            stats.hits,
            stats.l4_ident,
            stats.l2_equiv,
            stats.l3_canon_eq,
            stats.abi_diff,
            stats.body_differs,
            stats.compile_failed,
            stats.avg_instr_delta(),
        )?;
    }
    Ok(())
}
