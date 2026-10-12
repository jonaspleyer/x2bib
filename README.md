[![Crates.io Version](https://img.shields.io/crates/v/x2bib?style=flat-square)](https://crates.io/crates/x2bib)
![GitHub Actions Workflow Status](https://img.shields.io/github/actions/workflow/status/jonaspleyer/crate2bib/webapp.yml?style=flat-square&label=Build)
![GitHub Actions Workflow Status](https://img.shields.io/github/actions/workflow/status/jonaspleyer/crate2bib/test.yml?style=flat-square&label=Test)
![GitHub Actions Workflow Status](https://img.shields.io/github/actions/workflow/status/jonaspleyer/crate2bib/maturin.yml?style=flat-square&label=Release)
![GitHub Actions Workflow Status](https://img.shields.io/github/actions/workflow/status/jonaspleyer/crate2bib/pytest.yml?style=flat-square&label=Pytest)
[![PyPI - Version](https://img.shields.io/pypi/v/x2bib?style=flat-square)](https://pypi.org/project/x2bib/)
[![Static Badge](https://img.shields.io/badge/build-10.48550%2FarXiv.2511.07468-blue?style=flat-square&label=Preprint)](https://doi.org/10.48550/arXiv.2511.07468)

# x2bib

Converts various sources into BibLaTeX entries.

`x2bib` generates BibLaTeX entries for crates hosted on [crates.io](https://crates.io), packages on
[PyPI](https://pypi.org) and the [Julia General registry](https://github.com/JuliaRegistries/General),
as well as for DOIs, books (by ISBN) and items on [archive.org](https://archive.org).
It will further try to determine if a publication is already available by scanning the source
repository (github, codeberg or gitlab) for possible `CITATION.cff` or `citation.bib` files.
There are 4 distinct ways of using this package:

1. Webapp [jonaspleyer/.github.io/crate2bib](https://jonaspleyer.github.io/crate2bib/)
2. Python bindings [pypi.org/project/x2bib](https://pypi.org/project/x2bib/)
3. CLI tool [x2bib-cli](https://github.com/jonaspleyer/crate2bib/tree/main/x2bib-cli)
4. Rust crate [x2bib](https://crates.io/crates/x2bib)

## Search tree

A single query does not resolve to a single entry. Starting from the initial query, `x2bib`
walks a tree: each source may point at further areas to scan, and every visited node can
contribute one or more BibLaTeX entries. The package registries additionally expose a source
repository, which is scanned for citation files, one of which may in turn resolve a DOI.

The Rust library exposes this as a `futures::Stream` (see `x2bib::search`) so entries become
available asynchronously as the tree is traversed, primary entry first.

```mermaid
flowchart TD
    Q([Query])

    Q --> C[crates.io]
    Q --> P[PyPI]
    Q --> J[Julia]
    Q --> D[DOI]
    Q --> I[ISBN]
    Q --> A[archive.org]

    C --> R{{source repository}}
    P --> R
    J --> R

    R --> H[host:<br/>github / gitlab / codeberg]
    H --> F[citation files:<br/>CITATION.cff, citation.bib]
    F --> X[(doi.org<br/>via CITATION.cff<br/>preferred-citation)]

    %% Nodes that directly emit a BibLaTeX entry
    classDef emit fill:#e8f5e9,stroke:#2e7d32;
    class C,P,J,D,I,A,F,X emit;
```

Nodes shaded green emit BibLaTeX entries. `DOI`, `ISBN` and `archive.org` are terminal: they
yield a single entry and scan no further.

## Webapp
The webapp provides a simple interface to generate entries for particular crates with optionally
provided version numbers.
If multiple candidates for bibliography entries are available, they are all displayed.

[![](https://raw.githubusercontent.com/jonaspleyer/crate2bib/refs/heads/main/media/webapp-screenshot.png)](https://jonaspleyer.github.io/crate2bib)

## Python Example
The python bindings consist of only a single function `get_biblatex` which obtains the entry of the
specified crate.
Note that we have to provide a name for a user agent which is mandatory to access the API behind
[crates.io](https://crates.io).

```Python
import asyncio
from x2bib import get_biblatex

async def obtain_result():
    results = await get_biblatex(
        "serde", "1.0.228", "crate2bib-py-testing-serde-user-agent"
    )
    biblatex = results[0]
    print(biblatex)
```

```
> @software {Tolnay2025,
>     author = {David Tolnay},
>     title = {{serde}: A generic serialization/deserialization framework},
>     url = {https://github.com/serde-rs/serde},
>     date = {2025-09-27},
>     version = {1.0.228},
>     license = {MIT OR Apache-2.0},
> }
```

## CLI Tool
The CLI tool `x2bib` is a thin wrapper around the rust crate. Every source is exposed as its own
subcommand which prints the formatted BibLaTeX entry to stdout. Package registries take the package
as `name@version` (the version is optional and semver compliant).

```bash
x2bib crates-io serde@1.0
x2bib pypi numpy@2.1.0
x2bib julia DifferentialEquations
x2bib doi 10.21105/joss.07723
x2bib isbn 978-0-262-03384-8
x2bib archive-org variationofan02darw
```

```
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

## Rust Crate
The rust crate behind the previously listed approaches is directly available at
[crates.io/crates/x2bib](https://crates.io/crates/x2bib).
It provides more functionality compared to the previous approaches and separates various sources for
possible BibLaTeX entries such as Github and crates.io.

## Citing

```bibtex
@software{Pleyer2025crate2bib,
      title={crate2bib: Citing Rust crates made easy},
      author={Jonas Pleyer},
      year={2025},
      eprint={2511.07468},
      archivePrefix={arXiv},
      primaryClass={cs.DL},
      url={https://arxiv.org/abs/2511.07468},
}
```
