//! `savedata export <file> --out <json>` and `savedata import <json> --out <file>`: the PC
//! client's local save files (`savedata.dat`, `edit\editdata<n>.dat`) as JSON documents, and
//! built again from them byte for byte.

use crate::{Failure, inputs};
use clap::{Args, Subcommand};
use ddon_client::savedata::{SaveDocument, file_of_document};
use std::io::Write;
use std::path::PathBuf;

/// The save file commands.
#[derive(Subcommand, Debug)]
pub(crate) enum SavedataCommand {
    /// Write a save file as a JSON document: the file's header, entries and tail, which import
    /// reads, and its entries decoded field by field, which it does not; then print the save's
    /// type, its entries and whether its digest matches.
    Export(SaveArgs),
    /// Write a save file from the document export wrote: the same bytes when nothing was
    /// edited.
    Import(SaveArgs),
}

/// A save command's arguments.
#[derive(Args, Debug)]
pub(crate) struct SaveArgs {
    /// The file to read: a save file for export, a document for import.
    input: PathBuf,
    /// The file to write.
    #[arg(short = 'o', long)]
    out: PathBuf,
}

/// Runs a save file command.
pub(crate) fn run(command: &SavedataCommand, out: &mut impl Write) -> Result<(), Failure> {
    match command {
        SavedataCommand::Export(args) => export(args, out),
        SavedataCommand::Import(args) => import(args, out),
    }
}

fn refused(args: &SaveArgs, error: impl std::fmt::Display) -> Failure {
    Failure::Refused(format!("{}: {error}", args.input.display()))
}

fn export(args: &SaveArgs, out: &mut impl Write) -> Result<(), Failure> {
    let bytes = std::fs::read(&args.input).map_err(Failure::Input)?;
    let document = SaveDocument::read(&bytes).map_err(|error| refused(args, error))?;
    let json = serde_json::to_vec_pretty(&document).map_err(|error| refused(args, error))?;
    inputs::write(&args.out, &json).map_err(Failure::Output)?;
    let decoded = &document.decoded;
    let save_type = decoded
        .save_type
        .map_or_else(|| "unknown".to_owned(), |kind| format!("{kind:?}"));
    let digest = match document.digest_matches {
        Some(true) => "matches",
        Some(false) => "differs",
        None => "unavailable",
    };
    writeln!(
        out,
        "save\t{save_type}\tentries {}\tdigest {digest}\ttail {}",
        document.file.entries.len(),
        document.file.tail.0.len()
    )?;
    for (entry, name) in document.file.entries.iter().zip(&decoded.entries) {
        writeln!(
            out,
            "entry\t{}\t{}\t{}",
            name.key.unwrap_or("?"),
            name.type_name.unwrap_or("?"),
            if entry.is_binary() {
                format!("{} bytes", entry.data.0.len())
            } else {
                format!("{:#x}", entry.value)
            }
        )?;
    }
    for problem in &decoded.problems {
        writeln!(out, "problem\t{problem}")?;
    }
    writeln!(out, "wrote\t{}", args.out.display())?;
    Ok(())
}

fn import(args: &SaveArgs, out: &mut impl Write) -> Result<(), Failure> {
    let text = std::fs::read(&args.input).map_err(Failure::Input)?;
    let file = file_of_document(&text).map_err(|error| refused(args, error))?;
    let bytes = file.write().map_err(|error| refused(args, error))?;
    inputs::write(&args.out, &bytes).map_err(Failure::Output)?;
    writeln!(out, "wrote\t{}\t{} bytes", args.out.display(), bytes.len())?;
    Ok(())
}
