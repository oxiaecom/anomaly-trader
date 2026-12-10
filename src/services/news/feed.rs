use chrono::{DateTime, NaiveDate};
use laravel::time::Timestamp;
use roxmltree::Node;
use url::Url;

pub(super) struct Entry {
    pub id: Option<String>,
    pub url: Option<Url>,
    pub title: String,
    pub day: Option<NaiveDate>,
    pub time: Option<Timestamp>,
}

impl Entry {
    pub(super) fn new(id: Option<String>, url: Option<Url>, title: String, published: Option<&str>) -> Option<Self> {
        if title.trim().is_empty() || (id.is_none() && url.is_none()) {
            return None;
        }
        let instant = published.and_then(|value| {
            DateTime::parse_from_rfc3339(value)
                .or_else(|_| DateTime::parse_from_rfc2822(value))
                .ok()
        });
        let day = instant
            .map(|value| value.naive_utc().date())
            .or_else(|| published.and_then(|value| value.parse().ok()));
        let time = instant.and_then(|value| value.to_rfc3339().parse().ok());
        Some(Self {
            id,
            url,
            title,
            day,
            time,
        })
    }
}

pub(super) fn article_url(base: &Url, reference: &str) -> Option<Url> {
    let url = base.join(reference).ok()?;
    if !matches!(url.scheme(), "https" | "http") || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    Some(url)
}

pub(super) fn canonical_url(mut url: Url) -> String {
    url.set_fragment(None);
    if let Some(query) = url.query() {
        let retained = query
            .split('&')
            .filter(|parameter| {
                let raw_name = parameter.split_once('=').map_or(*parameter, |(name, _)| name);
                let name = url::form_urlencoded::parse(raw_name.as_bytes())
                    .next()
                    .map_or_else(String::new, |(name, _)| name.to_ascii_lowercase());
                !name.starts_with("utm_")
                    && !matches!(
                        name.as_str(),
                        "fbclid" | "gclid" | "dclid" | "msclkid" | "mc_cid" | "mc_eid"
                    )
            })
            .collect::<Vec<_>>()
            .join("&");
        url.set_query((!retained.is_empty()).then_some(retained.as_str()));
    }
    url.into()
}

pub(super) fn parse(xml: &str, base: &Url) -> laravel::Result<Vec<Entry>> {
    let doc =
        roxmltree::Document::parse(xml).map_err(|error| laravel::Error::msg(format!("Invalid feed XML: {error}")))?;
    let root = doc.root_element();
    let (container, entry_tag, id_tag, time_tag) = match root.tag_name().name() {
        "rss" => (
            child(root, "channel").ok_or_else(|| laravel::Error::msg("RSS channel missing"))?,
            "item",
            "guid",
            "pubDate",
        ),
        "RDF" => (root, "item", "guid", "date"),
        "feed" => (root, "entry", "id", "published"),
        _ => return Err(laravel::Error::msg("Response is not RSS or Atom")),
    };
    Ok(container
        .children()
        .filter(|node| node.has_tag_name(entry_tag))
        .filter_map(|item| {
            let link = item
                .children()
                .filter(|node| node.has_tag_name("link"))
                .find_map(|link| {
                    if link.attribute("rel").is_some_and(|rel| rel != "alternate") {
                        return None;
                    }
                    let reference = link.attribute("href").or_else(|| link.text())?.trim();
                    if reference.is_empty() {
                        return None;
                    }
                    let mut link_base = base.clone();
                    for ancestor in link.ancestors().collect::<Vec<_>>().into_iter().rev() {
                        if let Some(value) = ancestor.attribute(("http://www.w3.org/XML/1998/namespace", "base")) {
                            link_base = link_base.join(value).ok()?;
                        }
                    }
                    article_url(&link_base, reference)
                });
            Entry::new(
                field(item, id_tag).map(str::to_owned),
                link,
                field(item, "title").unwrap_or_default().to_owned(),
                field(item, time_tag).or_else(|| (entry_tag == "item").then(|| field(item, "date")).flatten()),
            )
        })
        .collect())
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|child| child.has_tag_name(name))
}

fn field<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    child(node, name)?
        .text()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}
