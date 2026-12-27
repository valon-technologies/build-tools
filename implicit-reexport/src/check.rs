use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use rayon::prelude::*;
use ruff_db::files::{File, FilePath, Files, system_path_to_file};
use ruff_db::parsed::parsed_module;
use ruff_db::source::{line_index, source_text};
use ruff_db::system::{OsSystem, System, SystemPath, SystemPathBuf};
use ruff_db::vendored::VendoredFileSystem;
use ruff_python_ast::visitor::{Visitor, walk_stmt};
use ruff_python_ast::{self as ast, PythonVersion};
use ruff_source_file::PositionEncoding;
use ruff_text_size::Ranged;
use serde::Serialize;
use ty_module_resolver::{
    FallibleStrategy, Module, ModuleName, SearchPathSettings, resolve_module,
    resolve_module_for_import_from,
};
use ty_python_core::program::{Program, ProgramSettings};
use ty_python_core::reachability_constraints::ScopedReachabilityConstraintId;
use ty_python_core::static_dunder_all::static_dunder_all;
use ty_python_core::{ProgramFile, global_scope, place_table, use_def_map};

use crate::config::{Config, Filters};

#[salsa::db]
#[derive(Clone)]
struct Database {
    storage: salsa::Storage<Self>,
    files: Arc<Files>,
    system: Arc<OsSystem>,
}

#[salsa::db]
impl salsa::Database for Database {}

#[salsa::db]
impl ruff_db::Db for Database {
    fn system(&self) -> &dyn System {
        self.system.as_ref()
    }

    fn files(&self) -> &Files {
        self.files.as_ref()
    }

    fn vendored(&self) -> &VendoredFileSystem {
        ty_vendored::file_system()
    }
}

#[salsa::db]
impl ty_module_resolver::Db for Database {}

#[salsa::db]
impl ty_python_core::Db for Database {
    fn should_check_file(&self, file: File) -> bool {
        !file.path(self).is_vendored_path()
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Diagnostic {
    pub path: String,
    pub line: usize,
    pub column: usize,
    pub provider: String,
    pub name: String,
}

pub fn check(root: &Path, paths: &[PathBuf], config: &Config) -> Result<Vec<Diagnostic>> {
    let filters = config.filters()?;
    let root_path = SystemPath::from_std_path(root).context("The project path must be UTF-8")?;
    let mut db = Database {
        storage: salsa::Storage::default(),
        files: Arc::default(),
        system: Arc::new(OsSystem::new(root_path)),
    };
    ruff_db::disable_eviction(&mut db);
    let mut roots = config.import_roots.clone();
    if roots.is_empty() {
        roots.push(PathBuf::from("."));
        if root.join("src").is_dir()
            && !root.join("src/__init__.py").is_file()
            && !root.join("src/__init__.pyi").is_file()
        {
            roots.insert(0, PathBuf::from("src"));
        }
    }
    let mut search = SearchPathSettings::new(resolve_paths(root, &roots)?);
    search.extra_paths = resolve_paths(root, &config.extra_paths)?;
    let mut settings = ProgramSettings::empty(ty_vendored::file_system());
    settings.python_version.version = config.python_version.parse::<PythonVersion>()?;
    settings.search_paths = search.to_search_paths(
        db.system.as_ref(),
        ty_vendored::file_system(),
        &FallibleStrategy,
    )?;

    let files = collect_sources(root, paths, &filters)?;
    let mut findings = files
        .par_iter()
        .map_with(db, |db, path| {
            scan_file(db, &settings, root, path, &filters)
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    findings.sort_unstable();
    Ok(findings)
}

fn resolve_paths(root: &Path, paths: &[PathBuf]) -> Result<Vec<SystemPathBuf>> {
    paths
        .iter()
        .map(|path| {
            SystemPathBuf::from_path_buf(root.join(path))
                .map_err(|path| anyhow::anyhow!("Import path must be UTF-8: {}", path.display()))
        })
        .collect()
}

fn collect_sources(root: &Path, paths: &[PathBuf], filters: &Filters) -> Result<Vec<PathBuf>> {
    let roots = if paths.is_empty() {
        vec![root.to_path_buf()]
    } else {
        paths
            .iter()
            .map(|path| root.join(path).canonicalize())
            .collect::<Result<Vec<_>, _>>()?
    };
    let mut files = Vec::new();
    for start in roots {
        anyhow::ensure!(
            start.starts_with(root),
            "Check path is outside the project: {}",
            start.display()
        );
        for entry in ignore::WalkBuilder::new(start).require_git(false).build() {
            let entry = entry?;
            let path = entry.path();
            if !entry.file_type().is_some_and(|kind| kind.is_file())
                || !path.extension().is_some_and(|extension| extension == "py")
            {
                continue;
            }
            if path
                .strip_prefix(root)
                .is_ok_and(|path| filters.includes_source(path))
            {
                files.push(path.to_path_buf());
            }
        }
    }
    files.sort_unstable();
    files.dedup();
    Ok(files)
}

fn scan_file(
    db: &Database,
    settings: &ProgramSettings,
    root: &Path,
    path: &Path,
    filters: &Filters,
) -> Result<Vec<Diagnostic>> {
    let system_path = SystemPath::from_std_path(path).context("The source path must be UTF-8")?;
    let file = system_path_to_file(db, system_path)
        .map_err(|err| anyhow::anyhow!("Reading {}: {err:?}", path.display()))?;
    let program = Program::from_settings(db, settings);
    let program_file = ProgramFile::new(db, file, program);
    let module = parsed_module(db, program_file.python_file(db)).load(db);
    let mut collector = Imports::default();
    for statement in module.suite() {
        collector.visit_stmt(statement);
    }
    let relative_path = path.strip_prefix(root)?.to_string_lossy();
    let mut findings = Vec::new();
    for import in collector.0 {
        let Some(provider) =
            resolve_module_for_import_from(db, program_file.as_importing_file(db), import)
        else {
            continue;
        };
        let Some(provider_file) = provider.file(db) else {
            continue;
        };
        let FilePath::System(provider_path) = provider_file.path(db) else {
            continue;
        };
        let Ok(relative_provider) = Path::new(provider_path.as_str()).strip_prefix(root) else {
            continue;
        };
        if provider_file == file
            || provider_file.is_stub(db)
            || !provider
                .search_path(db)
                .is_some_and(|path| path.is_first_party())
            || !filters.includes_provider(relative_provider)
        {
            continue;
        }

        let provider_file = ProgramFile::new(db, provider_file, program);
        for alias in &import.names {
            let name = alias.name.as_str();
            if name == "*"
                || !is_incidental(db, provider_file, name)
                || is_submodule(db, program_file, provider, name)
            {
                continue;
            }
            let source = source_text(db, file);
            let location = line_index(db, file).source_location(
                alias.name.start(),
                source.as_str(),
                PositionEncoding::Utf32,
            );
            findings.push(Diagnostic {
                path: relative_path.to_string(),
                line: location.line.get(),
                column: location.character_offset.get(),
                provider: provider.name(db).to_string(),
                name: name.to_owned(),
            });
        }
    }
    Ok(findings)
}

#[derive(Default)]
struct Imports<'a>(Vec<&'a ast::StmtImportFrom>);

impl<'a> Visitor<'a> for Imports<'a> {
    fn visit_stmt(&mut self, stmt: &'a ast::Stmt) {
        if let ast::Stmt::ImportFrom(import) = stmt {
            self.0.push(import);
        }
        walk_stmt(self, stmt);
    }
}

fn is_incidental(db: &Database, provider: ProgramFile<'_>, name: &str) -> bool {
    let scope = global_scope(db, provider);
    let places = place_table(db, scope);
    let Some(symbol) = places.symbol_id(name) else {
        return false;
    };

    let bindings = use_def_map(db, scope);
    let mut found_incidental = false;
    for row in bindings.end_of_scope_symbol_bindings(symbol) {
        if row.reachability_constraint == ScopedReachabilityConstraintId::ALWAYS_FALSE {
            continue;
        }
        if let Some(definition) = row.binding.definition() {
            if definition.is_reexported(db) {
                return false;
            }
            found_incidental = true;
        }
    }
    if !found_incidental {
        return false;
    }

    match static_dunder_all(db, provider) {
        Some(exports) => !exports.iter().any(|entry| entry.as_str() == name),
        // A computed __all__ can include additional names at runtime.
        None => places.symbol_id("__all__").is_none(),
    }
}

fn is_submodule<'db>(
    db: &'db Database,
    importer: ProgramFile<'db>,
    provider: Module<'db>,
    name: &str,
) -> bool {
    if !provider.kind(db).is_package() {
        return false;
    }
    let Some(child) = ModuleName::from_components([name]) else {
        return false;
    };
    let full_name = provider.name(db).join(&child);
    resolve_module(db, importer.as_importing_file(db), &full_name).is_some()
}
