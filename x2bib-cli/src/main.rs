use clap::{Parser, Subcommand};
use std::str::FromStr;
use x2bib::StreamExt;

#[derive(Parser, Debug)]
#[command(
    version,
    about = "Creates BibLaTeX entries from various sources (crates.io, PyPI, the Julia \
        registry, DOIs, ISBNs and archive.org).\n\n\
        This is a thin wrapper around the `x2bib` crate: every source is exposed as its own \
        subcommand which streams the formatted BibLaTeX entries to stdout.",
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

impl Command {
    /// Turns the chosen subcommand into a [x2bib::Query] and the [x2bib::SearchOptions] that
    /// drive the search tree. The package registries carry the repository-scan options; the
    /// terminal sources (DOI, ISBN, archive.org) only need the user agent.
    fn into_query_and_options(self, user_agent: String) -> (x2bib::Query, x2bib::SearchOptions) {
        let user_agent = Some(user_agent);
        let terminal = x2bib::SearchOptions {
            user_agent: user_agent.clone(),
            ..Default::default()
        };
        match self {
            Command::CratesIo(PackageArgs {
                package,
                branch_name,
                filenames,
            }) => (
                x2bib::Query::CratesIo {
                    name: package.name,
                    version: package.version,
                },
                x2bib::SearchOptions {
                    user_agent,
                    branch_name,
                    filenames,
                    ..Default::default()
                },
            ),
            Command::Pypi(PackageArgs {
                package,
                branch_name,
                filenames,
            }) => (
                x2bib::Query::PyPI {
                    name: package.name,
                    version: package.version,
                },
                x2bib::SearchOptions {
                    user_agent,
                    branch_name,
                    filenames,
                    ..Default::default()
                },
            ),
            Command::Julia(PackageArgs {
                package,
                branch_name,
                filenames,
            }) => (
                x2bib::Query::Julia {
                    name: package.name,
                    version: package.version,
                },
                x2bib::SearchOptions {
                    user_agent,
                    branch_name,
                    filenames,
                    ..Default::default()
                },
            ),
            Command::Doi { doi } => (x2bib::Query::Doi(doi), terminal),
            Command::Isbn { isbn } => (x2bib::Query::Isbn(isbn), terminal),
            Command::ArchiveOrg { url_or_identifier } => {
                (x2bib::Query::ArchiveOrg(url_or_identifier), terminal)
            }
        }
    }
}

#[async_std::main]
async fn main() {
    env_logger::init();

    let args = Args::parse();
    let (query, options) = args.command.into_query_and_options(args.user_agent);

    // Walk the search tree, printing every entry to stdout as soon as it is discovered.
    let mut entries = Box::pin(x2bib::search(query, options));
    while let Some(entry) = entries.next().await {
        match entry {
            Ok(bib) => println!("{bib}"),
            Err(e) => log::error!("{e}"),
        }
    }
}
