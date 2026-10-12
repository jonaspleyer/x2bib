[![Crates.io Version](https://img.shields.io/crates/v/x2bib-cli?style=flat-square)](https://crates.io/crates/x2bib-cli)
![GitHub Actions Workflow Status](https://img.shields.io/github/actions/workflow/status/jonaspleyer/crate2bib/webapp.yml?style=flat-square&label=Build)
![GitHub Actions Workflow Status](https://img.shields.io/github/actions/workflow/status/jonaspleyer/crate2bib/test.yml?style=flat-square&label=Test)

# x2bib - cli

A thin command-line wrapper around the [`x2bib`](https://crates.io/crates/x2bib) crate.
It generates BibLaTeX entries from a variety of sources: crates.io, PyPI, the Julia General
registry, DOIs, ISBNs and archive.org. Every source is exposed as its own subcommand and the
formatted entry is printed to stdout.

See also the [rust library](https://crates.io/crates/x2bib) which also provides
[python bindings](https://pypi.org/project/x2bib/).

## Installation

```bash
cargo install x2bib-cli
```

## Usage

Package registries (crates.io, PyPI, Julia) take the package as `name@version`, where the
version is optional and semver compliant:

```bash
$ x2bib crates-io cellular_raza@0.2.3
@software {Pleyer2025,
    author = {Jonas Pleyer},
    title = {{cellular_raza}: Cellular Agent-based Modeling from a Clean Slate},
    url = {https://github.com/jonaspleyer/cellular_raza},
    date = {2025-03-13},
    version = {0.2.3},
    license = {GPL-2.0},
}
```

```bash
$ x2bib pypi numpy@2.1.0
$ x2bib julia DifferentialEquations
```

Other sources take their natural identifier:

```bash
$ x2bib doi 10.21105/joss.07723
$ x2bib isbn 978-0-262-03384-8
$ x2bib archive-org variationofan02darw
```

### Subcommands

```text
Usage: x2bib [OPTIONS] <COMMAND>

Commands:
  crates-io    Generate a BibLaTeX entry for a crate hosted on crates.io
  pypi         Generate a BibLaTeX entry for a package hosted on PyPI
  julia        Generate a BibLaTeX entry for a package registered in the Julia General registry
  doi          Generate a BibTeX entry from a DOI (e.g. "10.21105/joss.07723")
  isbn         Generate a BibLaTeX entry from an ISBN (e.g. "978-0-262-03384-8")
  archive-org  Generate a BibLaTeX entry from an archive.org item
  help         Print this message or the help of the given subcommand(s)

Options:
  -u, --user-agent <USER_AGENT>  The name of the user-agent. Automation tools
                                 should specify this variable to indicate which
                                 user generates the requests. [default: x2bib-cli-user-agent]
  -h, --help                     Print help
  -V, --version                  Print version
```
