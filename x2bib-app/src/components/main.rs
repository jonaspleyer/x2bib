use dioxus::prelude::*;
use x2bib::StreamExt;

use super::source::Source;

#[derive(PartialEq, Props, Clone)]
pub struct Props {
    pub message: Element,
}

#[component]
pub fn Warning(props: Props) -> Element {
    rsx! {
        div { class: "admonition admonition-warning", {props.message} }
    }
}

#[component]
pub fn Error(props: Props) -> Element {
    rsx! {
        div { class: "admonition admonition-error", {props.message} }
    }
}

#[component]
pub fn Success(props: Props) -> Element {
    rsx! {
        div { class: "admonition admonition-success", {props.message} }
    }
}

#[component]
pub fn Note(props: Props) -> Element {
    rsx! {
        div { class: "admonition admonition-note", {props.message} }
    }
}

/// Keeps `pending` incremented while held; decrements on drop regardless of how the holder exits.
struct Pending(Signal<u32>);

impl Pending {
    fn start(mut pending: Signal<u32>) -> Self {
        *pending.write() += 1;
        Self(pending)
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        *self.0.write() -= 1;
    }
}

#[component]
pub fn Main() -> Element {
    let mut messages = use_signal(circ_buffer::RingBuffer::<_, 8>::new);
    let pending = use_signal(|| 0u32);

    let update_form = move |event: Event<FormData>| async move {
        event.prevent_default();

        let values: std::collections::HashMap<_, _> = event
            .data
            .values()
            .iter()
            .filter_map(|(k, v)| {
                if let FormValue::Text(t) = v {
                    Some((k.clone(), t.clone()))
                } else {
                    None
                }
            })
            .collect();

        let source = values
            .get("search_type")
            .and_then(|s| Source::from_id(s))
            .unwrap_or(Source::Crate);
        let input = values.get("input_text").cloned().unwrap_or_default();

        // Held for the whole search; its Drop fires on completion, error exhaustion or cancellation.
        let _pending = Pending::start(pending);

        // Drive the search stream, pushing each entry into the view as soon as it arrives.
        let mut stream = Box::pin(source.run(&input));
        while let Some(message) = stream.next().await {
            messages.write().push(message);
        }
    };

    rsx! {
        div { id: "hero", class: "middle",
            h1 { "x2bib" }
            h3 { "Get a BibLaTeX entry from various sources" }
            form { onsubmit: update_form,
                input {
                    name: "input_text",
                    r#type: "text",
                    value: "cellular-raza@0.4",
                }
                select { name: "search_type",
                    for source in Source::ALL {
                        option { value: source.id(), {source.id()} }
                    }
                }
                input { value: "search", r#type: "submit" }
            }
            h2 {
                "BibLaTeX"
                if pending() > 0 {
                    span { class: "spinner" }
                }
            }

            for i in 0..messages.read().len() {
                div { style: "margin: 0.5em;",
                    {&messages.read()[messages.read().len() - i - 1].clone()}
                }
            }

            h2 { "Sources" }
            table { class: "source-table",
                thead {
                    tr { th { "Source" } th { "Description" } }
                }
                tbody {
                    for source in Source::ALL {
                        tr {
                            td { {source.id()} }
                            td { {source.description()} }
                        }
                    }
                }
            }
        }
    }
}
