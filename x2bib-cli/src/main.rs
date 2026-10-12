use clap::{Parser, Subcommand};
use std::str::FromStr;

#[derive(Parser, Debug)]
#[command(
    version,
    about = "Creates BibLaTeX entries from various sources (crates.io, PyPI, the Julia \
        registry, DOIs, ISBNs and archive.org).\n\n\
        This is a thin wrapper around the `x2bib` crate: every source is exposed as its own \
        subcommand which prints the formatted BibLaTeX entry to stdout.",
    long_about = None,
    author,
)]
struct Args {
    #[command(subcommand)]
    command: Command,

    /// The name of the user-agent. Automation tools
    /// should specify this variable to indicate which
    /// user generates the requests.
    #[arg(
        short,
        long,
        global = true,
        default_value = "x2bib-cli-user-agent",
        verbatim_doc_comment
    )]
    user_agent: String,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Generate a BibLaTeX entry for a crate hosted on crates.io.
    CratesIo(PackageArgs),
    /// Generate a BibLaTeX entry for a package hosted on PyPI.
    Pypi(PackageArgs),
    /// Generate a BibLaTeX entry for a package registered in the Julia General registry.
    Julia(PackageArgs),
    /// Generate a BibTeX entry from a DOI (e.g. "10.21105/joss.07723").
    Doi {
        /// The DOI to resolve.
        doi: String,
    },
    /// Generate a BibLaTeX entry from an ISBN (e.g. "978-0-262-03384-8").
    Isbn {
        /// The ISBN-10 or ISBN-13 of the book.
        isbn: String,
    },
    /// Generate a BibLaTeX entry from an archive.org item.
    ArchiveOrg {
        /// The archive.org identifier or a full item URL.
        url_or_identifier: String,
    },
}

/// Arguments shared by the package-registry subcommands (crates.io, PyPI, Julia).
#[derive(clap::Args, Debug)]
struct PackageArgs {
    /// Package specified as `name@version`. The version is optional and semver compliant
    /// (eg. "serde@1", "serde@0.1", "serde"). Note that for crates.io underscores are
    /// synonymous to dashes.
    #[arg(verbatim_doc_comment)]
    package: Package,
    /// The name of the branch to use when scanning the source repository for citation files.
    #[arg(short, long)]
    branch_name: Option<String>,
    /// Citation files to look for inside the source repository.
    #[arg(long, default_values_t = [
        "CITATION.cff".to_string(),
        "citation.bib".to_string(),
    ])]
    filenames: Vec<String>,
}

/// A package name together with an optional version, parsed from `name@version`.
#[derive(Clone, Debug)]
struct Package {
    name: String,
    version: Option<String>,
}

impl FromStr for Package {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (name, version) = match s.split_once('@') {
            Some((name, version)) => (name, Some(version.to_string())),
            None => (s, None),
        };
        if name.is_empty() {
            return Err("the package name must not be empty".to_string());
        }
        Ok(Package {
            name: name.to_string(),
            version,
        })
    }
}

/// Print every successfully obtained entry to stdout and log errors.
fn print_entries(entries: Vec<x2bib::Result<x2bib::BibLaTeX>>) {
    for entry in entries {
        match entry {
            Ok(bib) => println!("{bib}"),
            Err(e) => log::error!("{e}"),
        }
    }
}

#[async_std::main]
async fn main() -> x2bib::Result<()> {
    env_logger::init();

    let args = Args::parse();
    let user_agent = Some(args.user_agent.as_str());

    match args.command {
        Command::CratesIo(p) => {
            let entries = x2bib::get_biblatex(
                &p.package.name,
                p.package.version.as_deref(),
                user_agent,
                p.branch_name.as_deref(),
                p.filenames.iter().map(|x| x.as_str()).collect(),
            )
            .await?;
            print_entries(entries);
        }
        Command::Pypi(p) => {
            let entries = x2bib::get_biblatex_pypi(
                &p.package.name,
                p.package.version.as_deref(),
                user_agent,
                p.branch_name.as_deref(),
                p.filenames.iter().map(|x| x.as_str()).collect(),
            )
            .await?;
            print_entries(entries);
        }
        Command::Julia(p) => {
            let entries = x2bib::get_biblatex_julia(
                &p.package.name,
                p.package.version.as_deref(),
                user_agent,
                p.branch_name.as_deref(),
                p.filenames.iter().map(|x| x.as_str()).collect(),
            )
            .await?;
            print_entries(entries);
        }
        Command::Doi { doi } => {
            let bib = x2bib::get_bibtex_doi_without_client(&doi, user_agent).await?;
            println!("{}", format_doi(bib));
        }
        Command::Isbn { isbn } => {
            let bib = x2bib::generate_biblatex_isbn_without_client(&isbn, user_agent).await?;
            println!("{bib}");
        }
        Command::ArchiveOrg { url_or_identifier } => {
            let bib =
                x2bib::generate_biblatex_archive_org_without_client(&url_or_identifier, user_agent)
                    .await?;
            println!("{bib}");
        }
    }

    Ok(())
}

/// Format a [x2bib::BibReturn] obtained from doi.org as an indented BibTeX string.
fn format_doi(bib: x2bib::BibReturn) -> String {
    let output = match bib {
        x2bib::BibReturn::BibFile(bib) => bib.to_biblatex_string(),
        x2bib::BibReturn::String(s) => s,
    };
    output.replace(",\n", ",\n    ").replace(",\n    }", ",\n}")
}
