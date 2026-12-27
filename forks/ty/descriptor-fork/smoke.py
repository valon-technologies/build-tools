"""Check the installed wheel's version, provenance, and descriptor behavior."""

import importlib.metadata
import os
import shutil
import subprocess
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
RELEASE = tomllib.loads((HERE / "release.toml").read_text())

REPRODUCER = """
from dataclasses import dataclass
from typing import assert_type

class Descriptor:
    def __get__(self, instance: object, owner: type | None = None) -> int:
        return 1

    def __set__(self, instance: object, value: int) -> None:
        pass

@dataclass
class Value:
    field: Descriptor

assert_type(Value(Descriptor()).field, Descriptor)
"""
PLUGIN = """
[tool.ty.plugins]
sqlalchemy-mapped-column-assignments = true

[[tool.ty.plugins.rules]]
name = "descriptor-storage"
action = "skip-descriptor-get"

[tool.ty.plugins.rules.match]
owner-kind = "dataclass"
declared-only = true
attribute-type-subclass-of = ["repro.Descriptor"]
"""


def smoke() -> None:
    metadata = importlib.metadata.metadata(RELEASE["name"])
    assert metadata["Version"] == RELEASE["version"], metadata["Version"]
    assert "Fork source, " + os.environ["TY_FORK_SOURCE_URL"] in metadata.get_all(
        "Project-URL", []
    )
    ty = shutil.which("ty")
    assert ty, "Wheel did not install the ty executable"
    assert RELEASE["version"] in subprocess.check_output([ty, "--version"], text=True)

    with tempfile.TemporaryDirectory(prefix="ty-descriptor-") as directory:
        project = Path(directory)
        (project / "repro.py").write_text(REPRODUCER)
        config = project / "pyproject.toml"
        config.touch()
        disabled = subprocess.run(
            [ty, "check", "--output-format", "concise", "repro.py"],
            cwd=project,
            capture_output=True,
            text=True,
            check=False,
        )
        assert disabled.returncode == 1, disabled
        assert (
            "invalid-argument-type" in disabled.stdout
            and "type-assertion-failure" in disabled.stdout
        ), disabled
        config.write_text(PLUGIN)
        subprocess.run([ty, "check", "repro.py"], cwd=project, check=True)


if __name__ == "__main__":
    smoke()
