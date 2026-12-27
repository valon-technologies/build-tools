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

## Examples

### Incidental import

`service.py` imports `Record` for its own use. Importing it through
`pkg.service` produces an `implicit-reexport` diagnostic in `app.py`.

```python
# pkg/models.py
class Record: ...
```

```python
# pkg/service.py
from .models import Record
```

```python
# app.py
from pkg.service import Record
```

Importing from the defining module is allowed. A real submodule can also
be imported from its parent package.

```python
# app.py
from pkg.models import Record
from pkg import models
```

### Explicit re-exports

When `pkg.service` is supposed to provide `Record`, a redundant alias marks
the export as intentional. With this provider, `from pkg.service import Record`
is allowed.

```python
# pkg/service.py
from .models import Record as Record
```

A literal `__all__` list or tuple also marks an intentional export.

```python
# pkg/service.py
from .models import Record

__all__ = ["Record"]
```

An alias with a different name still requires an explicit export. In this
example, `from pkg.service import PublicRecord` is flagged.

```python
# pkg/service.py
from .models import Record as PublicRecord
```

Listing the **exported** name in `__all__` makes that import valid.

```python
# pkg/service.py
from .models import Record as PublicRecord

__all__ = ["PublicRecord"]
```

A name defined in the provider is available directly. Names brought into a
provider by a wildcard import count as re-exports.

### Provider exemptions

To allow legacy consumers to keep importing `Record` through `pkg.service`,
exclude the provider in `pyproject.toml`.

```toml
[tool.implicit-reexport]
provider-exclude = ["pkg/service.py"]
```

This allows `from pkg.service import Record` from any checked file.
Imports inside `pkg/service.py` still follow the policy of their own providers.

## Where the policy lives

With mypy, the import and export logic runs during type checking.
`no_implicit_reexport` in `mypy.ini` controls the policy by provider module.

```ini
[mypy-pkg.*]
no_implicit_reexport = True

[mypy-pkg.service]
no_implicit_reexport = False
```

In the standalone checker, [the Rust check](src/check.rs) uses Astral's
module resolver and binding index to inspect the provider.
[The configuration loader](src/config.rs) reads the source and provider path
patterns from the project's TOML. This checker covers named `from` imports.
Mypy can also check qualified access such as `pkg.service.Record`.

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
