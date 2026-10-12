use std::future::Future;

use crate::{BibLaTeX, PlainBibLaTeX};

/// A git hosting service that can be scanned for citation files.
///
/// Every supported service is simply one variant of this enum. None of them is treated as more
/// important than the others. Adding support for a new git server therefore only requires adding a
/// new variant and filling in the matching arms of the methods below.
#[derive(Clone, Debug, PartialEq, Eq)]
enum GitHost {
    /// [github.com](https://github.com)
    GitHub,
    /// [codeberg.org](https://codeberg.org) (powered by Forgejo/Gitea)
    Codeberg,
    /// A [GitLab](https://gitlab.com) instance.
    ///
    /// GitLab can be self-hosted, so the instance is not necessarily reachable under `gitlab.com`.
    /// `base` stores the scheme and host of the instance (e.g. `https://gitlab.com` or
    /// `https://gitlab.example.com`), without a trailing slash.
    GitLab {
        /// Scheme and host of the GitLab instance.
        base: String,
    },
}

/// Describes how the raw contents of a file are encoded in a git host's response.
#[derive(Clone, Copy)]
enum ContentEncoding {
    /// The response body already is the raw file content (e.g. `raw.githubusercontent.com`).
    Raw,
    /// The response body is a JSON object with a base64-encoded `content` field, as returned by the
    /// Gitea/Forgejo contents API.
    GiteaJsonBase64,
}

/// Extracts the scheme and host (e.g. `https://gitlab.example.com`) of a repository URL if its host
/// looks like a GitLab instance.
///
/// Self-hosted instances can live under arbitrary domains, so they are recognized heuristically by
/// a host name that contains `gitlab`. This covers `gitlab.com` as well as instances such as
/// `gitlab.example.com`.
fn gitlab_base(repository: &str) -> Option<String> {
    let (scheme, rest) = repository.split_once("://")?;
    let host = rest.split('/').next()?;
    if host.contains("gitlab") {
        Some(format!("{scheme}://{host}"))
    } else {
        None
    }
}

impl GitHost {
    /// The domain (including a trailing slash) identifying this host inside a repository URL.
    fn domain(&self) -> String {
        match self {
            GitHost::GitHub => "github.com/".to_string(),
            GitHost::Codeberg => "codeberg.org/".to_string(),
            GitHost::GitLab { base } => {
                let host = base.split_once("://").map_or(base.as_str(), |(_, h)| h);
                format!("{host}/")
            }
        }
    }

    /// Detects which [GitHost] a repository URL belongs to, if any.
    ///
    /// The hosts are all considered equal; detection simply returns the first one that matches.
    fn detect(repository: &str) -> Option<Self> {
        if repository.contains("github.com/") {
            Some(GitHost::GitHub)
        } else if repository.contains("codeberg.org/") {
            Some(GitHost::Codeberg)
        } else {
            gitlab_base(repository).map(|base| GitHost::GitLab { base })
        }
    }

    /// URL of the API endpoint returning repository metadata (used to determine the default branch).
    fn api_repo_url(&self, owner: &str, repo: &str) -> String {
        match self {
            GitHost::GitHub => format!("https://api.github.com/repos/{owner}/{repo}"),
            GitHost::Codeberg => format!("https://codeberg.org/api/v1/repos/{owner}/{repo}"),
            // GitLab identifies a project by the URL-encoded `owner/repo` path.
            GitHost::GitLab { base } => format!("{base}/api/v4/projects/{owner}%2F{repo}"),
        }
    }

    /// URL from which the raw contents of `filename` on `branch_name` can be retrieved.
    fn content_url(&self, owner: &str, repo: &str, branch_name: &str, filename: &str) -> String {
        match self {
            GitHost::GitHub => format!(
                "https://raw.githubusercontent.com/\
                    {owner}/\
                    {repo}/\
                    refs/heads/\
                    {branch_name}/\
                    {filename}"
            ),
            GitHost::Codeberg => format!(
                "https://codeberg.org/api/v1/repos/\
                    {owner}/\
                    {repo}/\
                    contents/\
                    {filename}/\
                    ?ref={branch_name}"
            ),
            GitHost::GitLab { base } => format!(
                "{base}/api/v4/projects/\
                    {owner}%2F{repo}/\
                    repository/files/\
                    {filename}/\
                    raw?ref={branch_name}"
            ),
        }
    }

    /// How the content returned by [GitHost::content_url] is encoded.
    fn content_encoding(&self) -> ContentEncoding {
        match self {
            GitHost::GitHub => ContentEncoding::Raw,
            GitHost::Codeberg => ContentEncoding::GiteaJsonBase64,
            // GitLab's `.../raw` endpoint returns the file content directly.
            GitHost::GitLab { .. } => ContentEncoding::Raw,
        }
    }
}

/// Extracts the plain file content from a host's response according to the given [ContentEncoding].
///
/// Returns `Ok(None)` if the file does not exist.
async fn extract_content(
    response: impl Future<Output = Result<reqwest::Response, reqwest::Error>>,
    encoding: ContentEncoding,
    repository: &str,
    filename: &str,
) -> crate::Result<Option<String>> {
    let response = response.await?;
    let not_found = response.status().as_u16() == 404;
    match encoding {
        ContentEncoding::Raw => {
            let text = response.text().await?;
            if not_found || text.to_lowercase().trim() == "404: not found" {
                #[cfg(feature = "log")]
                log::warn!(
                    "Could not find file \"{filename}\" in repository \"{repository}\". \
                        Skipping this file.",
                );
                let _ = (repository, filename);
                Ok(None)
            } else {
                Ok(Some(text))
            }
        }
        ContentEncoding::GiteaJsonBase64 => {
            if not_found {
                return Ok(None);
            }
            use base64::Engine;
            let json = response.json::<serde_json::Value>().await?;
            if let Some(content) = json.get("content") {
                let content = content.as_str().unwrap_or_default();
                let bytes = base64::prelude::BASE64_STANDARD.decode(content)?;
                Ok(Some(String::from_utf8(bytes).unwrap_or_default()))
            } else {
                Ok(None)
            }
        }
    }
}

async fn response_to_biblatex(
    client: reqwest::Client,
    response: impl Future<Output = Result<reqwest::Response, reqwest::Error>>,
    repository: String,
    filename: String,
    search_doi: bool,
    encoding: ContentEncoding,
) -> crate::Result<Vec<crate::Result<crate::BibLaTeX>>> {
    let text = match extract_content(response, encoding, &repository, &filename).await? {
        Some(text) => text,
        None => return Ok(vec![]),
    };
    let chunks: Vec<_> = filename.split(".").collect();
    let extension = chunks.get(1);
    #[cfg(feature = "log")]
    log::trace!("Checking file extensions in repository");
    let mut results = vec![];
    match extension {
        Some(&"bib") => results.push(
            biblatex::Bibliography::parse(&text)
                // .map_err(crate::Err::BibLaTeXParsing)
                .map(|x| {
                    BibLaTeX::Plain(PlainBibLaTeX {
                        bibliography: crate::BibReturn::BibFile(x),
                        repository,
                        filename,
                    })
                })
                .map_err(crate::Err::from),
        ),
        Some(&"cff") => {
            // Try to obtain plain BibLaTeX entry from doi
            let citation_cff = citeworks_cff::from_str(&text);
            if search_doi {
                if let Some(doi) = citation_cff
                    .as_ref()
                    .ok()
                    .and_then(|x| x.preferred_citation.as_ref().and_then(|p| p.doi.as_ref()))
                {
                    match crate::get_bibtex_doi(doi, client).await {
                        Ok(bib) => results.push(Ok(crate::BibLaTeX::Plain(PlainBibLaTeX {
                            bibliography: bib,
                            repository,
                            filename,
                        }))),
                        Err(e) => {
                            #[cfg(feature = "log")]
                            log::warn!("Received error: \"{e}\" during doi.org request.");
                            let _ = e;
                        }
                    }
                }
            }

            results.push(
                citation_cff
                    .map(BibLaTeX::CITATIONCFF)
                    .map_err(crate::Err::from),
            )
        }
        None => (),
        Some(x) => {
            return Err(crate::Err::FiletypeUnsupported(format!(
                "the {x} filetype is currently not supported"
            )))
        }
    }

    Ok(results)
}

/// Splits a repository URL into its `(owner, repo)` path segments for the given [GitHost].
fn parse_owner_repo(repository: &str, host: &GitHost) -> Option<(String, String)> {
    let segments: Vec<_> = repository.split(host.domain().as_str()).collect();
    let tail = segments.get(1)?;
    let mut parts = tail.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    Some((owner.to_string(), repo.to_string()))
}

/// Determines the branch to scan: the explicitly requested `branch_name` if given, otherwise the
/// repository's default branch (falling back to `main`).
async fn resolve_branch(
    client: &reqwest::Client,
    host: &GitHost,
    owner: &str,
    repo: &str,
    branch_name: Option<&str>,
) -> crate::Result<String> {
    if let Some(branch_name) = branch_name {
        return Ok(branch_name.to_string());
    }
    let response = client
        .get(host.api_repo_url(owner, repo))
        .send()
        .await?
        .json::<serde_json::Value>()
        .await?;

    Ok(if let Some(default_branch) = response.get("default_branch") {
        #[cfg(feature = "log")]
        log::trace!("Determined default branch {default_branch}");
        default_branch.to_string().replace('"', "")
    } else {
        #[cfg(feature = "log")]
        log::info!("Automatically chose default branch \"main\"");
        "main".to_string()
    })
}

/// Searches a git-hosted repository for citation files, yielding each entry as it is discovered.
///
/// This is the streaming counterpart of [githost_search_files]: instead of collecting every result
/// into a [Vec] it returns a [`futures_core::Stream`] so entries become available asynchronously as
/// the repository is scanned, one citation file after another. It forms the second level of the
/// search tree described in [crate::search].
///
/// The git hosting service is detected automatically from the repository URL. Currently
/// [github.com](https://github.com), [codeberg.org](https://codeberg.org) and
/// [GitLab](https://gitlab.com) instances (including self-hosted ones) are supported and all
/// treated equally.
pub fn githost_search_files_stream(
    client: reqwest::Client,
    repository: String,
    filenames: Vec<String>,
    branch_name: Option<String>,
    search_doi: bool,
) -> impl futures_core::Stream<Item = crate::Result<crate::BibLaTeX>> {
    async_stream::stream! {
        let host = match GitHost::detect(&repository) {
            Some(host) => host,
            None => {
                #[cfg(feature = "log")]
                {
                    log::warn!("Cannot query {repository}");
                    log::warn!(
                        "Currently only github, codeberg & gitlab repositories are supported."
                    );
                }
                return;
            }
        };

        if filenames.is_empty() {
            #[cfg(feature = "log")]
            log::info!("Did not find any matching filenames");
            return;
        }

        let (owner, repo) = match parse_owner_repo(&repository, &host) {
            Some(owner_repo) => owner_repo,
            None => return,
        };

        // If a branch name was specified we search there and nowhere else
        let branch_name =
            match resolve_branch(&client, &host, &owner, &repo, branch_name.as_deref()).await {
                Ok(branch_name) => branch_name,
                Err(e) => {
                    yield Err(e);
                    return;
                }
            };

        for filename in filenames {
            let rq = host.content_url(&owner, &repo, &branch_name, &filename);
            #[cfg(feature = "log")]
            log::trace!("Requesting {} information for file \"{rq}\"", host.domain());
            let file_content = client.get(&rq).send();
            #[cfg(feature = "log")]
            log::trace!("Converting response to BibLaTeX");
            match response_to_biblatex(
                client.clone(),
                file_content,
                repository.clone(),
                filename,
                search_doi,
                host.content_encoding(),
            )
            .await
            {
                Ok(entries) => {
                    for entry in entries {
                        yield entry;
                    }
                }
                Err(e) => yield Err(e),
            }
        }
    }
}

/// Searches a git-hosted repository for citation files, collecting every entry into a [Vec].
///
/// This is a convenience wrapper around [githost_search_files_stream] for callers that do not need
/// to consume results incrementally.
///
/// The git hosting service is detected automatically from the repository URL. Currently
/// [github.com](https://github.com), [codeberg.org](https://codeberg.org) and
/// [GitLab](https://gitlab.com) instances (including self-hosted ones) are supported and all
/// treated equally.
pub async fn githost_search_files(
    client: &reqwest::Client,
    repository: &str,
    filenames: Vec<&str>,
    branch_name: Option<&str>,
    search_doi: bool,
) -> crate::Result<Vec<crate::Result<crate::BibLaTeX>>> {
    use futures_util::StreamExt;
    let stream = githost_search_files_stream(
        client.clone(),
        repository.to_string(),
        filenames.into_iter().map(String::from).collect(),
        branch_name.map(String::from),
        search_doi,
    );
    Ok(stream.collect::<Vec<_>>().await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_known_hosts() {
        assert_eq!(
            GitHost::detect("https://github.com/serde-rs/serde"),
            Some(GitHost::GitHub)
        );
        assert_eq!(
            GitHost::detect("https://codeberg.org/sarah/faer"),
            Some(GitHost::Codeberg)
        );
        assert_eq!(GitHost::detect("https://example.com/foo/bar"), None);
    }

    #[test]
    fn detect_gitlab_dot_com_and_self_hosted() {
        assert_eq!(
            GitHost::detect("https://gitlab.com/group/project"),
            Some(GitHost::GitLab {
                base: "https://gitlab.com".to_string()
            })
        );
        assert_eq!(
            GitHost::detect("https://gitlab.example.com/group/project"),
            Some(GitHost::GitLab {
                base: "https://gitlab.example.com".to_string()
            })
        );
    }

    #[test]
    fn gitlab_urls_are_built_correctly() {
        let host = GitHost::GitLab {
            base: "https://gitlab.com".to_string(),
        };
        assert_eq!(host.domain(), "gitlab.com/");
        assert_eq!(
            host.api_repo_url("group", "project"),
            "https://gitlab.com/api/v4/projects/group%2Fproject"
        );
        assert_eq!(
            host.content_url("group", "project", "main", "CITATION.cff"),
            "https://gitlab.com/api/v4/projects/group%2Fproject/repository/files/CITATION.cff/raw?ref=main"
        );
    }
}
