use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct Config {
    include: Vec<String>,
    exclude: Vec<String>,
    provider_include: Vec<String>,
    provider_exclude: Vec<String>,
    pub import_roots: Vec<PathBuf>,
    pub extra_paths: Vec<PathBuf>,
    pub python_version: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            include: vec!["**/*.py".to_owned()],
            exclude: Vec::new(),
            provider_include: vec!["**".to_owned()],
            provider_exclude: Vec::new(),
            import_roots: Vec::new(),
            extra_paths: Vec::new(),
            python_version: "3.12".to_owned(),
        }
    }
}

impl Config {
    pub fn load(root: &Path, file: Option<&Path>) -> Result<Self> {
        let standalone = root.join("implicit-reexport.toml");
        let pyproject = root.join("pyproject.toml");
        let file = file
            .or_else(|| standalone.is_file().then_some(standalone.as_path()))
            .or_else(|| pyproject.is_file().then_some(pyproject.as_path()));
        let Some(file) = file else {
            return Ok(Self::default());
        };

        let text =
            fs::read_to_string(file).with_context(|| format!("Reading {}", file.display()))?;
        let result = if file
            .file_name()
            .is_some_and(|name| name == "pyproject.toml")
        {
            let document: toml::Value = toml::from_str(&text)?;
            let Some(settings) = document
                .get("tool")
                .and_then(|tool| tool.get("implicit-reexport"))
            else {
                return Ok(Self::default());
            };
            settings.clone().try_into()
        } else {
            toml::from_str(&text)
        };
        result.with_context(|| format!("Reading configuration from {}", file.display()))
    }

    pub fn filters(&self) -> Result<Filters> {
        Ok(Filters {
            include: compile("include", &self.include)?,
            exclude: compile("exclude", &self.exclude)?,
            provider_include: compile("provider-include", &self.provider_include)?,
            provider_exclude: compile("provider-exclude", &self.provider_exclude)?,
        })
    }
}

pub struct Filters {
    include: GlobSet,
    exclude: GlobSet,
    provider_include: GlobSet,
    provider_exclude: GlobSet,
}

impl Filters {
    pub fn includes_source(&self, path: &Path) -> bool {
        self.include.is_match(path) && !self.exclude.is_match(path)
    }

    pub fn includes_provider(&self, path: &Path) -> bool {
        self.provider_include.is_match(path) && !self.provider_exclude.is_match(path)
    }
}

fn compile(name: &str, patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let glob = GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .with_context(|| format!("Invalid {name} glob {pattern:?}"))?;
        builder.add(glob);
    }
    Ok(builder.build()?)
}
