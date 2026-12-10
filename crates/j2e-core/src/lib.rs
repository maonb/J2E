pub mod ast;
pub mod erc;
pub mod error;
pub mod netlist;
pub mod wiring;

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

use ast::{MaoDocument, WireStatement};
pub use ast::{PinElecType, PinInfo};
pub use erc::{run_erc, run_erc_with_catalog};
use erc::ErcReport;
use error::J2eError;
use netlist::Netlist;

/// Generate a deterministic UUIDv4-formatted stable UID from a seed (for components and sheets).
pub fn generate_uid(seed: &str) -> String {
    let mut h1 = DefaultHasher::new();
    seed.hash(&mut h1);
    let a = h1.finish();

    let mut h2 = DefaultHasher::new();
    (seed, 0x9E37_79B9_7F4A_7C15u64).hash(&mut h2);
    let b = h2.finish();

    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        (a >> 32) as u32,
        ((a >> 16) & 0xffff) as u16,
        (a & 0x0fff) as u16,
        ((b >> 48) as u16 & 0x3fff) | 0x8000,
        b & 0xffff_ffff_ffff
    )
}

/// Parse a `.mao` document from a YAML string, validate its version, and parse all wiring statements.
pub fn parse_mao_str(input: &str) -> Result<(MaoDocument, Vec<WireStatement>), J2eError> {
    let doc: MaoDocument = serde_yaml::from_str(input)?;
    if doc.mao != "0.1" {
        return Err(J2eError::UnsupportedVersion {
            found: doc.mao.clone(),
        });
    }

    let mut statements = Vec::with_capacity(doc.nets.len());
    for (idx, raw) in doc.nets.iter().enumerate() {
        let stmt = wiring::parse_wire_statement(idx, raw)?;
        statements.push(stmt);
    }

    Ok((doc, statements))
}

/// Read and parse a `.mao` file from disk.
pub fn parse_mao_file(path: &Path) -> Result<(MaoDocument, Vec<WireStatement>), J2eError> {
    let content = std::fs::read_to_string(path)?;
    parse_mao_str(&content)
}

/// Parse and compile a `.mao` string directly into a resolved `Netlist`.
pub fn compile_mao_str(input: &str) -> Result<Netlist, J2eError> {
    let (doc, statements) = parse_mao_str(input)?;
    Ok(netlist::compile_netlist(&doc, &statements))
}

/// Parse, compile, and run ERC on a `.mao` file from disk.
pub fn check_mao_file(path: &Path) -> Result<(Netlist, ErcReport), J2eError> {
    let (doc, statements) = parse_mao_file(path)?;
    let netlist = netlist::compile_netlist(&doc, &statements);
    let report = erc::run_erc(&netlist);
    Ok((netlist, report))
}
