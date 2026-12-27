# Fork snapshots

`ty/` contains the SQLAlchemy wheel fork at `47a48b91d5f5846ceefd892274c6382a814ef168` and pins Ruff at `650cd513d4cb3f50c2694b68a895e2a5e86854f1`. Its two patches implement annotation-only dataclass descriptor storage and declarative mapped-column assignments. [Source snapshot](https://github.com/ronald-braunstein/ty/tree/47a48b91d5f5846ceefd892274c6382a814ef168) · [Release](https://github.com/ronald-braunstein/ty/releases/tag/sqlalchemy-fork-v1.5.0.post2)

The previous ty implementation of the implicit re-export check is available in the original fork. [Historical branch](https://github.com/ronald-braunstein/ty/tree/57c5c589e3ba7240a1d6794c45030f26b60dcf5e)

`rtest/` contains `rtest-forked-constants` 0.0.48rc13 at `07c88c4b6458cd3f68424b760d8b7a53bf7eb32d` and pins Ruff at `5b27c1ccfaa230fb195855f5cf3404a21e3379cd`. [Source snapshot](https://github.com/ronald-braunstein/rtest/tree/07c88c4b6458cd3f68424b760d8b7a53bf7eb32d) · [Release](https://github.com/ronald-braunstein/rtest/releases/tag/v0.0.48rc13)

Each snapshot includes its original MIT license and build configuration. Each build uses a separate SHA-1 checkout of its pinned Ruff source. These build directories are ignored by the parent repository.

## Build a fork

Build ty in a fresh checkout. The prepare script fetches the pinned Ruff commit, checks the source tree, applies the patches, and updates wheel metadata. Pass a permalink to the source used for the build.

```sh
source_commit=$(git rev-parse HEAD)
cd forks/ty
uv run --no-project --python 3.12 python descriptor-fork/prepare.py \
  --source-url "https://github.com/valon-technologies/build-tools/blob/$source_commit/forks/ty/descriptor-fork/README.md"
uvx --from maturin==1.15.0 maturin build --release --locked
```

In a fresh repository checkout, initialize rtest's pinned Ruff checkout and build rtest from its own directory with a compatible Python interpreter available to maturin.

```sh
test ! -e forks/rtest/ruff &&
  git init --object-format=sha1 forks/rtest/ruff &&
  git -C forks/rtest/ruff fetch --depth=1 --no-tags https://github.com/astral-sh/ruff.git 5b27c1ccfaa230fb195855f5cf3404a21e3379cd &&
  git -C forks/rtest/ruff checkout --detach FETCH_HEAD &&
  test "$(git -C forks/rtest/ruff rev-parse HEAD)" = 5b27c1ccfaa230fb195855f5cf3404a21e3379cd &&
  cd forks/rtest &&
  uvx --from maturin==1.15.0 maturin build --release --locked
```

## Refresh a snapshot

Select the public fork commit, copy its tracked files, and preserve its license. Record the Ruff commit from `ruff` in the source tree. Update ty's pins and patch list in `descriptor-fork/release.toml`, or update rtest's initialization commands here. Test the new snapshot in a fresh checkout.
