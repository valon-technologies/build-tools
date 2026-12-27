# Implicit re-export checker

`implicit-reexport` checks named `from module import name` imports in project
Python files. It reports a name whose provider imported it without exporting it
explicitly. Import from the defining module, or make the re-export intentional
using `__all__` or a redundant alias such as `from origin import Name as Name`.

```sh
implicit-reexport check --project .
```

Use `--format json` for structured diagnostics, or pass individual files or
directories after the options. Exit codes are 0 for a clean check, 1 for
diagnostics, and 2 for usage, configuration, or filesystem errors.

The check uses Astral's module resolver and Python binding index. It accepts
direct package submodules and respects wildcard imports in the provider. It
checks named imports from project `.py` modules. Providers with a computed
`__all__` are treated conservatively.

## Configuration

In `pyproject.toml`:

```toml
[tool.implicit-reexport]
include = ["src/**/*.py", "tests/**/*.py"]
exclude = ["src/generated/**"]
provider-include = ["src/**"]
provider-exclude = ["src/legacy/**"]
import-roots = ["src", "."]
python-version = "3.12"
```

The include and exclude patterns select consumers. The provider patterns
select modules that supply names, so a consumer inside an exempt provider
directory can still be checked when it imports from a strict provider.
Paths and patterns are relative to the project root. The default scans
`.py` files and checks all first-party providers. By default, module
resolution uses the project root and a conventional `src` root when present.
Set `extra-paths` to include custom stub search paths.

A standalone `implicit-reexport.toml` uses the same keys at the top level
without the `[tool.implicit-reexport]` header. Use `--config` to select a
different configuration file.

## Build

Use Rust 1.100 and run `cargo build --locked --release` from this directory.
GitHub Releases provide Python wheels that install the executable and tar
archives for direct use. Both use the same binary for each platform.
