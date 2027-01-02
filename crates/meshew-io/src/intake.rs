// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 David Meeker
// SPDX-FileCopyrightText: 2026 mestrode

//! The input intake seam (ADR 0018): the one home of the knowledge which
//! reader reads which input file, with which side outputs and which
//! format flag. `resolve_input` owns the filename resolution
//! transliterated from the tangle.cpp main() (extension split, .poly
//! probe before the FEMM probes, default extension by the pslg switch);
//! `read_input` owns the bounded-lock open pre-check and the three-way
//! reader dispatch. The CLI driver and the reader test harness are thin
//! adapters over this module.

use crate::console::ConsoleSink;
use crate::fem_reader::{probe_fem_input, read_fem_file};
use crate::file_io::{OpenMode, file_exists, open_with_retry};
use crate::mesh::{Mesh, Options, TangleError};
use crate::poly_reader::{read_node_file, read_poly_file};

/// The interchange input formats and the readers behind the intake seam.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputFormat {
    Node,
    Poly,
    Fem,
}

impl InputFormat {
    /// The lowercase format name, the reader-kind vocabulary of the A3
    /// reader oracle.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::Poly => "poly",
            Self::Fem => "fem",
        }
    }
}

/// A resolved input: the filename to read and the output basename.
#[derive(Clone, Debug)]
pub struct ResolvedInput {
    pub input_file: String,
    pub base: String,
}

/// Resolves an input name the way the tangle.cpp main() does: a name with
/// an extension is honored as-is, a bare base is probed for .poly first
/// and then for the FEMM extensions in the vendor order, and a name that
/// still carries no extension gets the default implied by the switches
/// (.poly under -p, else .node). The probes are attribute queries, not
/// opens: a lock-held file still exists and must resolve.
pub fn resolve_input(input_file: &str, opts: &Options) -> ResolvedInput {
    let mut input = input_file.to_string();
    let mut base = input.clone();
    let mut ext = String::new();
    if let Some(dot) = base.rfind('.') {
        ext = base[dot..].to_string();
        base.truncate(dot);
    }
    if ext.is_empty() {
        if file_exists(&format!("{input}.poly")) {
            ext = ".poly".to_string();
            input.push_str(&ext);
        } else if let Some(resolved) = probe_fem_input(&input) {
            ext = resolved[input.len()..].to_string();
            base = resolved[..input.len()].to_string();
            input = resolved;
        }
    }
    if ext.is_empty() {
        ext = if opts.pslg { ".poly" } else { ".node" }.to_string();
        input.push_str(&ext);
    }
    ResolvedInput {
        input_file: input,
        base,
    }
}

/// The extension slice a filename carries from its last dot ("" when it
/// carries none), the way the tangle.cpp main() splits the input name.
fn filename_ext(filename: &str) -> &str {
    match filename.rfind('.') {
        Some(dot) => &filename[dot..],
        None => "",
    }
}

/// The format a resolved input reads as: a FEMM extension reads as FEMM,
/// otherwise the pslg switch or a .poly extension reads as a PSLG, and
/// everything else reads as a plain node list.
fn input_format(filename: &str, opts: &Options) -> InputFormat {
    let ext = filename_ext(filename);
    if matches!(ext, ".fem" | ".fee" | ".feh" | ".fec") {
        InputFormat::Fem
    } else if opts.pslg || ext == ".poly" {
        InputFormat::Poly
    } else {
        InputFormat::Node
    }
}

/// Reads a resolved input through the one intake seam: the bounded-lock
/// open pre-check (the "Cannot open" NoFile reason), then the three-way
/// reader dispatch. Fills the interchange Mesh in place, forces the
/// options each format implies (the FEMM option matrix inside the FEMM
/// reader, pslg on the poly branch), collects the attribute and marker
/// counts the writers need, and returns the format it read.
pub fn read_input(
    filename: &str,
    mesh: &mut Mesh,
    opts: &mut Options,
    n_attribs: &mut i32,
    n_markers: &mut i32,
    sink: &mut dyn ConsoleSink,
) -> Result<InputFormat, TangleError> {
    if open_with_retry(filename, OpenMode::Input, true, sink).is_none() {
        return Err(TangleError::NoFile(format!("Cannot open {filename}")));
    }
    match input_format(filename, opts) {
        InputFormat::Fem => {
            read_fem_file(filename, mesh, opts, sink)?;
            Ok(InputFormat::Fem)
        }
        InputFormat::Poly => {
            opts.pslg = true;
            read_poly_file(filename, mesh, n_attribs, sink)?;
            Ok(InputFormat::Poly)
        }
        InputFormat::Node => {
            read_node_file(filename, mesh, n_attribs, n_markers, sink)?;
            Ok(InputFormat::Node)
        }
    }
}
