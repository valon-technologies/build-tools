# Implicit re-export checker

Run the checker from your project root. Configuration is optional.

```sh
implicit-reexport check --project .
```

The checker looks at named `from module import name` imports in project Python
files. It flags a name that the supplying module imported without making it
part of its public API. Import from the module that defines the name, or make
the re-export explicit.

Use `--format json` for structured diagnostics. You can also pass files or
directories after the options. Exit codes are 0 for a clean check, 1 for
findings, and 2 for usage, configuration, or filesystem errors.

## A small project

```text
.
├── app.py
└── pkg/
    ├── __init__.py
    ├── models.py
    └── service.py
```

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
from pkg.service import Record  # flagged
```

`app.py` is the **consumer**. `pkg/service.py` is the **provider**. It imports
`Record` for its own use. The following imports are allowed because one names
the defining module and the other names a real submodule.

```python
# app.py
from pkg.models import Record
from pkg import models
```

### Make an export explicit

If `pkg.service` is meant to provide `Record`, either version below makes
`from pkg.service import Record` valid.

```python
# pkg/service.py
from .models import Record as Record
```

```python
# pkg/service.py
from .models import Record

__all__ = ["Record"]
```

A renamed import stays private until you export it. In this example,
`from pkg.service import PublicRecord` is flagged.

```python
# pkg/service.py
from .models import Record as PublicRecord
```

List the name that consumers actually import to make it public.

```python
# pkg/service.py
from .models import Record as PublicRecord

__all__ = ["PublicRecord"]
```

The checker accepts locally defined names, wildcard exports, and names listed
in a literal `__all__` list or tuple. It treats computed `__all__` values
conservatively.

## Choose where the rule applies

Path patterns are relative to the project root. Both pairs of settings are
optional and work independently.

| Settings | What they match in the example above | Default |
| --- | --- | --- |
| `include` and `exclude` | The file containing the import, `app.py` | Scan project Python files |
| `provider-include` and `provider-exclude` | The file supplying the name, `pkg/service.py` | Check all first-party providers |

Mypy already has both concepts. Its file selection controls where analysis
starts, and its `no_implicit_reexport` settings control which modules must
export names explicitly. If you used this mypy policy:

```ini
[mypy-pkg.*]
no_implicit_reexport = True

[mypy-pkg.service]
no_implicit_reexport = False
```

Use these provider paths in `pyproject.toml`.

```toml
[tool.implicit-reexport]
provider-include = ["pkg/**"]
provider-exclude = ["pkg/service.py"]
```

Leave `include` unset so the checker still scans `app.py`. The exception
follows `pkg/service.py` wherever it's imported. Imports **inside**
`pkg/service.py` still follow the policy of whichever module supplies each
name.

### Check most of a directory with several provider exemptions

```text
.
├── pyproject.toml
├── app/
│   ├── __init__.py
│   ├── models.py
│   ├── service.py
│   ├── compat/
│   │   └── exports.py
│   ├── generated/
│   │   └── exports.py
│   └── legacy/
│       ├── consumer.py
│       └── exports.py
└── tools/
    └── report.py
```

Scan imports in both `app/` and `tools/`. Require explicit exports from
providers in `app/`, with exceptions for three directories.

```toml
[tool.implicit-reexport]
include = ["app/**/*.py", "tools/**/*.py"]
provider-include = ["app/**"]
provider-exclude = [
    "app/compat/**",
    "app/generated/**",
    "app/legacy/**",
]
```

Suppose `app/models.py` defines `Record`, and `app/service.py` and the three
`exports.py` files each contain `from app.models import Record`. The checker
reports the first import in `tools/report.py` and accepts the other three.

```python
# tools/report.py
from app.service import Record as ServiceRecord  # flagged
from app.compat.exports import Record as CompatRecord  # allowed
from app.generated.exports import Record as GeneratedRecord  # allowed
from app.legacy.exports import Record as LegacyRecord  # allowed
```

The checker also reports this import. The exception for `app/legacy/` applies
when a file there **provides** a name. Here it **consumes** a name from the
strict provider `app/service.py`.

```python
# app/legacy/consumer.py
from app.service import Record  # flagged
```

### Optional settings

- `python-version` defaults to `"3.12"`. Set it for a different target
  version. Mypy's `python_version` is optional too and defaults to the
  Python interpreter running mypy.
- By default, module resolution looks in the project root and a conventional
  `src/` root if present. Set `import-roots` to choose different roots, or
  `extra-paths` for custom stub search paths.
- A standalone `implicit-reexport.toml` uses the same keys at the top level.
  Use `--config` to select a different file.

This checker handles named `from` imports. Mypy can also check qualified
attribute access such as `pkg.service.Record`.

## Build

Use Rust 1.100 and run `cargo build --locked --release` from this directory.
GitHub Releases provide Python wheels that install the executable and tar
archives for direct use. Both use the same binary for each platform.
