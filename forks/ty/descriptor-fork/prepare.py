"""Apply the pinned descriptor patch and set the wheel metadata."""

import argparse
import subprocess
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
RELEASE = tomllib.loads((HERE / "release.toml").read_text())
RUFF_UPSTREAM = "https://github.com/astral-sh/ruff.git"


def git(directory: Path, *args: str) -> str:
    return subprocess.check_output(
        ["git", "-C", str(directory), *args], text=True
    ).strip()


def replace_once(source: str, old: str, new: str) -> str:
    if source.count(old) != 1:
        raise ValueError(f"Expected one occurrence of {old!r} in upstream metadata")
    return source.replace(old, new, 1)


def check_ruff(ruff: Path, revision: str) -> None:
    if not (ruff / ".git").exists() or Path(
        git(ruff, "rev-parse", "--show-toplevel")
    ).resolve() != ruff.resolve():
        raise ValueError(f"Expected a separate Ruff checkout at {ruff}")
    if git(ruff, "rev-parse", "--show-object-format") != "sha1":
        raise ValueError(f"Expected a SHA-1 Ruff checkout at {ruff}")
    if git(ruff, "rev-parse", "HEAD") != revision:
        raise ValueError(f"Ruff checkout at {ruff} must be at {revision}")
    if git(ruff, "status", "--porcelain", "--untracked-files=all"):
        raise ValueError(f"Ruff checkout at {ruff} must be clean before applying patches")


def prepare_ruff() -> Path:
    ruff = ROOT / "ruff"
    revision = RELEASE["ruff_commit"]
    if ruff.is_symlink() or (ruff.exists() and not ruff.is_dir()):
        raise ValueError(f"Expected a Ruff directory at {ruff}")
    if not ruff.exists() or not any(ruff.iterdir()):
        with tempfile.TemporaryDirectory(prefix="ruff-checkout-", dir=ROOT) as stage:
            checkout = Path(stage) / "ruff"
            checkout.mkdir()
            git(checkout, "init", "--object-format=sha1")
            git(checkout, "fetch", "--depth=1", "--no-tags", RUFF_UPSTREAM, revision)
            git(checkout, "checkout", "--detach", "FETCH_HEAD")
            check_ruff(checkout, revision)
            checkout.rename(ruff)
    check_ruff(ruff, revision)
    return ruff


def prepare(source_url: str) -> None:
    upstream_version = RELEASE["upstream_version"]
    version = RELEASE["version"]
    ruff = prepare_ruff()
    for patch in RELEASE["patches"]:
        git(ruff, "apply", "--index", str(HERE / patch))
    git(ruff, "diff", "--cached", "--check")

    project = ROOT / "pyproject.toml"
    contents = replace_once(
        project.read_text(),
        '[project]\nname = "ty"\n',
        f'[project]\nname = "{RELEASE["name"]}"\n',
    )
    contents = replace_once(
        contents, f'version = "{upstream_version}"', f'version = "{version}"'
    )
    contents = replace_once(
        contents,
        "[project.urls]\n",
        f'[project.urls]\n"Fork source" = "{source_url}"\n',
    )
    project.write_text(contents)

    dist = ROOT / "dist-workspace.toml"
    dist.write_text(
        replace_once(
            dist.read_text(),
            f'version = "{upstream_version}"',
            f'version = "{version}"',
        )
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source-url", required=True)
    prepare(parser.parse_args().source_url)
