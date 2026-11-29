//! CLI de ingesta offline: convierte un snapshot verificado en un informe
//! normalizado y, opcionalmente, en sentencias SQL para `data_imports`.
//!
//! La red queda fuera del binario. `tools/fetch_indicators.py` descarga y
//! sella el snapshot; este binario solo valida, normaliza y persiste.

use std::path::{Path, PathBuf};

use data_pipeline::snapshot::{build_import_report, ImportReport, IngestManifest, Snapshot};
use policy_core::DomainResult;

fn usage() -> ! {
    eprintln!(
        "Uso: govsim-ingest --snapshot <ruta> --manifest <ruta> [--minor-unit 2]\n\
         \x20     [--report <ruta.json>] [--sql <ruta.sql>] [--check]"
    );
    std::process::exit(2);
}

struct Args {
    snapshot: PathBuf,
    manifest: PathBuf,
    minor_unit: u8,
    report: Option<PathBuf>,
    sql: Option<PathBuf>,
    check: bool,
}

fn parse_args() -> Args {
    let mut snapshot = None;
    let mut manifest = None;
    let mut minor_unit = 2;
    let mut report = None;
    let mut sql = None;
    let mut check = false;

    let mut iter = std::env::args().skip(1);
    while let Some(flag) = iter.next() {
        match flag.as_str() {
            "--snapshot" => snapshot = Some(PathBuf::from(iter.next().unwrap_or_else(|| usage()))),
            "--manifest" => manifest = Some(PathBuf::from(iter.next().unwrap_or_else(|| usage()))),
            "--minor-unit" => {
                minor_unit = iter
                    .next()
                    .unwrap_or_else(|| usage())
                    .parse()
                    .unwrap_or_else(|_| usage());
            }
            "--report" => report = Some(PathBuf::from(iter.next().unwrap_or_else(|| usage()))),
            "--sql" => sql = Some(PathBuf::from(iter.next().unwrap_or_else(|| usage()))),
            "--check" => check = true,
            "--help" | "-h" => usage(),
            other => {
                eprintln!("argumento desconocido: {other}");
                usage();
            }
        }
    }

    Args {
        snapshot: snapshot.unwrap_or_else(|| usage()),
        manifest: manifest.unwrap_or_else(|| usage()),
        minor_unit,
        report,
        sql,
        check,
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> DomainResult<T> {
    let raw = std::fs::read_to_string(path)
        .map_err(|error| policy_core::DomainError::NotFound(format!("{path:?}: {error}")))?;
    serde_json::from_str(&raw).map_err(|error| {
        policy_core::DomainError::validation(path.display().to_string(), error.to_string())
    })
}

fn write_text(path: &Path, content: &str) -> DomainResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            policy_core::DomainError::validation("output.path", error.to_string())
        })?;
    }
    std::fs::write(path, content)
        .map_err(|error| policy_core::DomainError::validation("output.path", error.to_string()))
}

fn sql_literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn sql_for_imports(report: &ImportReport) -> String {
    let mut out = String::from("-- Generado por govsim-ingest; no editar a mano.\n");
    for source in &report.sources {
        let row_count = report
            .bindings
            .iter()
            .filter(|binding| binding.source == source.id)
            .count()
            + report
                .calibration
                .values()
                .filter(|value| value.source == source.id)
                .count();
        let metadata = serde_json::json!({
            "country": report.country,
            "year": report.year,
            "sourceName": source.name,
            "license": source.license,
            "unavailable": report.unavailable,
        })
        .to_string();
        out.push_str(&format!(
            "INSERT INTO data_imports (source, dataset, vintage, retrieved_at, row_count, checksum, metadata)\n\
             VALUES ({}, {}, {}, {}, {}, {}, {}::jsonb)\n\
             ON CONFLICT (source, dataset, vintage, checksum) DO NOTHING;\n",
            sql_literal(&source.id),
            sql_literal(&format!("govsim-snapshot-{}-{}", report.country, report.year)),
            sql_literal(&report.year.to_string()),
            sql_literal(&report.retrieved_at),
            row_count,
            sql_literal(&report.snapshot_checksum),
            sql_literal(&metadata),
        ));
    }
    out
}

fn main() {
    let args = parse_args();
    let snapshot: Snapshot = read_json(&args.snapshot).expect("leer snapshot");
    let manifest: IngestManifest = read_json(&args.manifest).expect("leer manifiesto");

    if args.check {
        snapshot.verify().expect("checksum del snapshot");
        println!(
            "OK {}: {} observaciones, sha256 {}",
            args.snapshot.display(),
            snapshot.series.len(),
            snapshot.checksum
        );
        return;
    }

    let report =
        build_import_report(&snapshot, &manifest, args.minor_unit).expect("normalizar snapshot");
    let json = serde_json::to_string_pretty(&report).expect("serializar informe") + "\n";
    if let Some(path) = &args.report {
        write_text(path, &json).expect("escribir informe");
        eprintln!("Informe escrito en {}", path.display());
    } else {
        print!("{json}");
    }
    if let Some(path) = &args.sql {
        write_text(path, &sql_for_imports(&report)).expect("escribir SQL");
        eprintln!("SQL escrito en {}", path.display());
    }
}
