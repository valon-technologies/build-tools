# SQLAlchemy typing in ty

This build of [ty](https://github.com/astral-sh/ty) adds an opt-in rule for
annotation-only fields in standard dataclasses. For a matching field, the
instance stores the descriptor object. Fields assigned a descriptor on the
class continue to use its descriptor protocol.
[Upstream issue](https://github.com/astral-sh/ty/issues/5146)

The `ty-forked-for-sqlalchemy` wheel provides the `ty` executable.
Install it in its own environment so it has a separate executable from stock
ty. The [release manifest](release.toml) records the upstream packaging and
Rust source revisions. Each wheel links to the commit used to build it.

## Dataclass descriptor storage

Add this to the project's `pyproject.toml` and use the fully qualified name of
the descriptor class you want to match. Subclasses of that class also match.

```toml
[[tool.ty.plugins.rules]]
name = "sqlalchemy-dataclass-descriptor-fields"
action = "skip-descriptor-get"

[tool.ty.plugins.rules.match]
owner-kind = "dataclass"
declared-only = true
attribute-type-subclass-of = ["sqlalchemy.orm.attributes.InstrumentedAttribute"]
```

## Declarative mapped columns

SQLAlchemy uses `Mapped[T] = mapped_column(...)` in declarative models and replaces
the initializer with an instrumented attribute. The initializer is typed as
`MappedColumn[Any]`, which can trigger `unsound-assignment`. Enable this option
to accept that initializer in annotated fields of `DeclarativeBase` and
`DeclarativeBaseNoMeta` subclasses.

```toml
[tool.ty.plugins]
sqlalchemy-mapped-column-assignments = true
```

The option applies to the declaration. ty still checks type compatibility on
instance writes and ordinary assignments.

## Build a release

Use the upstream ty tag and the Ruff revision it pins as the base for the
patches listed in `release.toml`. Update the manifest and apply the patches
with `uv run --no-project --python 3.12 python descriptor-fork/prepare.py
--source-url <commit permalink>` from `forks/ty`. Use the permalink to this
README at the build commit. The prepare script fetches the pinned Ruff commit
into a separate checkout in `ruff/`. An existing checkout must match the pin
and be clean.

The **Build ty wheels** workflow builds and smoke-tests x86-64 and ARM64 wheels
on Linux and macOS when the fork changes on `main`. Use the wheels built from
the same source commit for the GitHub Release.
