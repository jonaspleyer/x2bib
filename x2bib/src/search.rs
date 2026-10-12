//! The unified, streaming search interface of this crate.
//!
//! A [search](search) walks a small tree: an initial [Query] (the root) resolves a primary
//! BibLaTeX entry and, where applicable, discovers a source repository. That repository forms the
//! next level of the tree and is scanned for citation files, each of which may in turn expand into
//! further entries (for example a `CITATION.cff` whose `preferred-citation` points at a DOI).
//!
//! ```text
//! Query (crates.io / PyPI / Julia / DOI / ISBN / archive.org)
//! └── repository (github / gitlab / codeberg)          [only for package registries]
//!     └── citation files (CITATION.cff, citation.bib)
//!         └── DOI (doi.org, from a CITATION.cff preferred-citation)
//! ```
//!
//! Instead of collecting everything up front, [search] returns a [`futures_core::Stream`] so each
//! entry becomes available as soon as its node in the tree has been visited. This is the
//! Rust-native, asynchronously consumable interface; the entries can be driven with the usual
//! combinators via the re-exported [StreamExt] trait. [search_collect] is a thin convenience
//! wrapper for callers that just want a sorted [Vec].

use crate::{BibLaTeX, PlainBibLaTeX};

pub use futures_core::Stream;
pub use futures_util::StreamExt;

/// A source that can be queried for BibLaTeX entries — the root of a [search] tree.
///
/// Every supported source is simply one variant of this enum and all of them are treated equally.
/// The package registries ([`Query::CratesIo`], [`Query::PyPI`], [`Query::Julia`]) additionally
/// expose a source repository that is scanned for further citation files; the remaining variants
/// are terminal and yield a single entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Query {
    /// A crate hosted on [crates.io](https://crates.io).
    CratesIo {
        /// The exact name of the crate.
        name: String,
        /// An optional semver-compliant version requirement.
        version: Option<String>,
    },
    /// A package hosted on [PyPI](https://pypi.org).
    PyPI {
        /// The name of the package.
        name: String,
        /// An optional version.
        version: Option<String>,
    },
    /// A package registered in the Julia General registry.
    Julia {
        /// The name of the package.
        name: String,
        /// An optional version.
        version: Option<String>,
    },
    /// A [DOI](https://www.doi.org/), resolved directly via doi.org.
    Doi(String),
    /// A book identified by its [ISBN](https://en.wikipedia.org/wiki/ISBN).
    Isbn(String),
    /// An item hosted on [archive.org](https://archive.org), given as a details URL or identifier.
    ArchiveOrg(String),
}

/// Options controlling how a [search] traverses the tree.
#[derive(Clone, Debug)]
pub struct SearchOptions {
    /// The user agent to use for all requests.
    pub user_agent: Option<String>,
    /// The branch to scan in a discovered repository. If `None` the default branch is used.
    pub branch_name: Option<String>,
    /// The citation files to look for inside a discovered repository.
    pub filenames: Vec<String>,
    /// Whether to resolve DOIs referenced by a `CITATION.cff` against doi.org.
    pub search_doi: bool,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            user_agent: None,
            branch_name: None,
            filenames: vec!["CITATION.cff".to_string(), "citation.bib".to_string()],
            search_doi: true,
        }
    }
}

/// Searches `query` and returns a [`Stream`] of BibLaTeX entries.
///
/// The stream yields entries in the order they are visited while walking the search tree: the
/// primary entry for the [Query] first, followed by any citation files discovered in the source
/// repository (see [crate::githost_search_files_stream]). Each item is an individual
/// [`crate::Result`] so a failure at one node does not terminate the whole stream — the stream
/// itself only ends once the tree has been fully traversed.
pub fn search(query: Query, options: SearchOptions) -> impl Stream<Item = crate::Result<BibLaTeX>> {
    async_stream::stream! {
        let client = match crate::create_client(options.user_agent.as_deref(), None) {
            Ok(client) => client,
            Err(e) => {
                yield Err(e);
                return;
            }
        };

        // Level 1: resolve the primary entry and, where available, a source repository to scan.
        let repository: Option<String> = match query {
            Query::CratesIo { name, version } => {
                let api = crates_io_api::AsyncClient::with_http_client(
                    client.clone(),
                    web_time::Duration::from_millis(1000),
                );
                match crate::generate_biblatex_crates_io(&name, version.as_deref(), &api).await {
                    Ok(entry) => {
                        let url = entry.url.clone();
                        yield Ok(BibLaTeX::CratesIO(entry));
                        url
                    }
                    Err(e) => {
                        yield Err(e);
                        None
                    }
                }
            }
            Query::PyPI { name, version } => {
                match crate::generate_biblatex_pypi(&name, version.as_deref(), &client).await {
                    Ok(entry) => {
                        let url = entry.url.clone();
                        yield Ok(BibLaTeX::PyPI(entry));
                        url
                    }
                    Err(e) => {
                        yield Err(e);
                        None
                    }
                }
            }
            Query::Julia { name, version } => {
                match crate::generate_biblatex_julia(&name, version.as_deref(), &client).await {
                    Ok(entry) => {
                        let url = entry.url.clone();
                        yield Ok(BibLaTeX::Julia(entry));
                        url
                    }
                    Err(e) => {
                        yield Err(e);
                        None
                    }
                }
            }
            Query::Doi(doi) => {
                match crate::get_bibtex_doi(&doi, client.clone()).await {
                    Ok(bibliography) => yield Ok(BibLaTeX::Plain(PlainBibLaTeX {
                        bibliography,
                        repository: format!("https://doi.org/{doi}"),
                        filename: doi,
                    })),
                    Err(e) => yield Err(e),
                }
                None
            }
            Query::Isbn(isbn) => {
                match crate::generate_biblatex_isbn(&isbn, &client).await {
                    Ok(entry) => yield Ok(BibLaTeX::ISBN(entry)),
                    Err(e) => yield Err(e),
                }
                None
            }
            Query::ArchiveOrg(identifier) => {
                match crate::generate_biblatex_archive_org(&identifier, &client).await {
                    Ok(entry) => yield Ok(BibLaTeX::ArchiveOrg(entry)),
                    Err(e) => yield Err(e),
                }
                None
            }
        };

        // Level 2: scan the discovered repository for further citation files.
        if let Some(repository) = repository {
            let entries = crate::githost_search_files_stream(
                client,
                repository,
                options.filenames,
                options.branch_name,
                options.search_doi,
            );
            futures_util::pin_mut!(entries);
            while let Some(entry) = entries.next().await {
                yield entry;
            }
        }
    }
}

/// Convenience wrapper around [search] that drives the stream to completion and returns every
/// entry collected into a [Vec], sorted by descending priority (see [BibLaTeX]).
pub async fn search_collect(
    query: Query,
    options: SearchOptions,
) -> Vec<crate::Result<BibLaTeX>> {
    let mut results = search(query, options).collect::<Vec<_>>().await;
    results.sort_by_key(|x| u8::MAX - x.as_ref().map(|x| x.priority()).unwrap_or_default());
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn crates_io_streams_primary_entry_first() {
        let query = Query::CratesIo {
            name: "serde".to_string(),
            version: None,
        };
        let options = SearchOptions {
            user_agent: Some("x2bib-stream-test-user-agent".to_string()),
            ..Default::default()
        };

        let stream = search(query, options);
        futures_util::pin_mut!(stream);

        // The first entry yielded by the tree is always the primary crates.io entry.
        let first = stream
            .next()
            .await
            .expect("stream should yield at least one entry")
            .expect("primary crates.io lookup should succeed");
        assert!(matches!(first, BibLaTeX::CratesIO(_)));

        // Draining the rest (the repository scan) must not hang.
        while stream.next().await.is_some() {}
    }
}
