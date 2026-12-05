//! The files a converting command takes (`texture`, `export`, `import`): each input file, and
//! each file of the command's kind under an input folder, with the path its output goes to.
//! A folder's files keep their path under `--out`, a named file goes there by its name; two
//! inputs whose outputs would be the same file are both refused, never one written over the
//! other.

use ddon_client_fs::Finding;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// One file to convert: where it is, and its output's path, which the command may extend.
pub(crate) struct Job {
    pub(crate) input: PathBuf,
    pub(crate) output: PathBuf,
}

/// The jobs, sorted by input path, and the inputs refused because another's output is theirs.
pub(crate) struct Plan {
    pub(crate) jobs: Vec<Job>,
    pub(crate) refused: Vec<Finding>,
}

/// How a command picks and names its files.
pub(crate) struct Naming {
    /// Whether a file under an input folder is one the command converts; a named file always is.
    pub(crate) wanted: fn(&Path) -> bool,
    /// A file's output path from its path under `--out`.
    pub(crate) output: fn(&Path) -> PathBuf,
}

/// The plan for `inputs` written under `out`.
pub(crate) fn plan(inputs: &[PathBuf], out: &Path, naming: &Naming) -> io::Result<Plan> {
    let mut jobs = Vec::new();
    for input in inputs {
        if input.is_dir() {
            for path in ddon_client_fs::walk(input)? {
                if !(naming.wanted)(&path) {
                    continue;
                }
                let relative = path.strip_prefix(input).unwrap_or(&path);
                let output = out.join((naming.output)(relative));
                jobs.push(Job {
                    input: path,
                    output,
                });
            }
        } else {
            let name = input.file_name().unwrap_or(input.as_os_str());
            jobs.push(Job {
                input: input.clone(),
                output: out.join((naming.output)(Path::new(name))),
            });
        }
    }
    jobs.sort_by(|a, b| (&a.input, &a.output).cmp(&(&b.input, &b.output)));
    // An input named twice, on its own or under a named folder, is converted once.
    jobs.dedup_by(|a, b| a.input == b.input && a.output == b.output);
    Ok(refuse_shared_outputs(jobs))
}

/// The jobs whose output no other job has; each of the others becomes a finding. Outputs are
/// compared without case, as Windows' file system names them.
fn refuse_shared_outputs(jobs: Vec<Job>) -> Plan {
    let key = |job: &Job| job.output.to_string_lossy().to_lowercase();
    let mut inputs = BTreeMap::<String, Vec<PathBuf>>::new();
    for job in &jobs {
        inputs.entry(key(job)).or_default().push(job.input.clone());
    }
    let mut plan = Plan {
        jobs: Vec::new(),
        refused: Vec::new(),
    };
    for job in jobs {
        let sharing = inputs.get(&key(&job)).map_or(&[][..], Vec::as_slice);
        match sharing.iter().find(|other| **other != job.input) {
            None => plan.jobs.push(job),
            Some(other) => plan.refused.push(Finding {
                what: format!(
                    "its output {} would also be {}'s: give each its own --out",
                    job.output.display(),
                    other.display()
                ),
                archive: job.input,
            }),
        }
    }
    plan
}

/// Writes `bytes` to `path`, creating its folder.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, bytes)
}

/// `path` with `.suffix` appended to its name.
pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}

/// Whether `path`'s extension is `extension`, without case.
pub(crate) fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .and_then(|found| found.to_str())
        .is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

/// One job's result: the kind of file converted, or why it failed.
pub(crate) type Converted = Result<&'static str, String>;

/// What a converting command reports: how many files it converted of each kind, and why each
/// other one failed.
pub(crate) struct Summary {
    pub(crate) counts: BTreeMap<&'static str, usize>,
    pub(crate) findings: Vec<Finding>,
}

impl Summary {
    /// The refused inputs, then each job's input and its result.
    pub(crate) fn of(refused: Vec<Finding>, results: Vec<(PathBuf, Converted)>) -> Self {
        let mut summary = Self {
            counts: BTreeMap::new(),
            findings: refused,
        };
        for (input, result) in results {
            match result {
                Ok(kind) => *summary.counts.entry(kind).or_default() += 1,
                Err(what) => summary.findings.push(Finding {
                    archive: input,
                    what,
                }),
            }
        }
        summary.findings.sort_by(|a, b| a.archive.cmp(&b.archive));
        summary
    }

    /// Writes one `<label>\t<kind>\t<count>` line per kind, `<total>\t<count>`, then each
    /// finding; fails with their number.
    pub(crate) fn print(
        &self,
        label: &str,
        total: &str,
        out: &mut impl std::io::Write,
    ) -> Result<(), crate::Failure> {
        for (kind, count) in &self.counts {
            writeln!(out, "{label}\t{kind}\t{count}")?;
        }
        self.print_total(total, out)
    }

    /// Writes `<total>\t<count>`, then each finding; fails with their number.
    pub(crate) fn print_total(
        &self,
        total: &str,
        out: &mut impl std::io::Write,
    ) -> Result<(), crate::Failure> {
        writeln!(out, "{total}\t{}", self.counts.values().sum::<usize>())?;
        for finding in &self.findings {
            writeln!(
                out,
                "finding\t{}\t{}",
                finding.archive.display(),
                finding.what
            )?;
        }
        match self.findings.len() {
            0 => Ok(()),
            count => Err(crate::Failure::Findings(count)),
        }
    }
}
