# Build tools

- [Implicit re-export checker](implicit-reexport/README.md)
- [Pinned ty and rtest fork sources](forks/README.md)

## Releases

The [checker workflow](.github/workflows/implicit-reexport-binaries.yml) and
[ty workflow](.github/workflows/ty-wheels.yml) build and smoke-test each
changed tool on Linux and macOS. To publish, attach the verified platform
artifacts to a GitHub Release tagged at the commit used for the build.

The [wheel index](wheel-indexes/python-tools.html) lists release wheel URLs
and SHA-256 hashes. Use a commit permalink to the index in dependency locks.
