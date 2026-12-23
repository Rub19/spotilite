//! An artist's biography, from Wikipedia, asked for only on a click.
//!
//! Wikidata names the article by the artist's Spotify id, so no other artist
//! of the same name can be shown.

use std::time::Duration;

use serde_json::Value;

const WIKIDATA: &str = "https://www.wikidata.org/w/api.php";
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Biography {
    /// The article's introduction, as written.
    pub text: String,
    pub url: String,
}

/// The biography of the artist with this Spotify id, in `language` or else
/// in English; `None` when there is no article.
pub async fn fetch(
    http: &reqwest::Client,
    artist: &str,
    language: &str,
) -> Result<Option<Biography>, String> {
    if artist.is_empty() || !artist.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Ok(None);
    }
    let found = get(
        http,
        WIKIDATA,
        &[
            ("action", "query"),
            ("list", "search"),
            ("srsearch", &format!("haswbstatement:P1902={artist}")),
        ],
    )
    .await?;
    let Some(entity) = entity(&found) else {
        return Ok(None);
    };
    let links = get(
        http,
        WIKIDATA,
        &[
            ("action", "wbgetentities"),
            ("ids", entity),
            ("props", "sitelinks"),
        ],
    )
    .await?;
    let Some((language, title)) = article(&links, entity, language) else {
        return Ok(None);
    };
    let page = get(
        http,
        &format!("https://{language}.wikipedia.org/w/api.php"),
        &[
            ("action", "query"),
            ("prop", "extracts|info"),
            ("exintro", "1"),
            ("explaintext", "1"),
            ("inprop", "url"),
            ("redirects", "1"),
            ("titles", title),
        ],
    )
    .await?;
    Ok(introduction(&page))
}

async fn get(http: &reqwest::Client, api: &str, query: &[(&str, &str)]) -> Result<Value, String> {
    let answer = http
        .get(api)
        .query(&[("format", "json"), ("formatversion", "2")])
        .query(query)
        .timeout(TIMEOUT)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| error.without_url().to_string())?;
    let answer: Value = answer
        .json()
        .await
        .map_err(|error| error.without_url().to_string())?;
    // A refusal comes as a success with an error inside.
    match answer["error"]["info"].as_str() {
        Some(error) => Err(error.to_owned()),
        None => Ok(answer),
    }
}

/// The one entity with the id; several would be a mistake in Wikidata.
fn entity(found: &Value) -> Option<&str> {
    match found["query"]["search"].as_array()?.as_slice() {
        [one] => one["title"].as_str(),
        _ => None,
    }
}

/// The language and title of the entity's article.
fn article<'a>(
    links: &'a Value,
    entity: &str,
    language: &'a str,
) -> Option<(&'a str, &'a str)> {
    let links = &links["entities"][entity]["sitelinks"];
    [language, "en"].into_iter().find_map(|language| {
        let title = links[format!("{language}wiki")]["title"].as_str()?;
        Some((language, title))
    })
}

fn introduction(page: &Value) -> Option<Biography> {
    let page = &page["query"]["pages"][0];
    let text = page["extract"].as_str()?.trim();
    let url = page["fullurl"].as_str()?;
    (!text.is_empty() && url.starts_with("https://")).then(|| Biography {
        text: text.to_owned(),
        url: url.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_artist_is_found_by_id_and_read_in_a_language_that_has_them() {
        let one = json!({"query": {"search": [{"title": "Q185828"}]}});
        assert_eq!(entity(&one), Some("Q185828"));
        for unsure in [
            json!({"query": {"search": []}}),
            json!({"query": {"search": [{"title": "Q1"}, {"title": "Q2"}]}}),
            json!({}),
        ] {
            assert_eq!(entity(&unsure), None);
        }

        let links = json!({"entities": {"Q1": {"sitelinks": {
            "enwiki": {"title": "Daft Punk"}, "frwiki": {"title": "Daft Punk (groupe)"}
        }}}});
        assert_eq!(article(&links, "Q1", "fr"), Some(("fr", "Daft Punk (groupe)")));
        assert_eq!(article(&links, "Q1", "pl"), Some(("en", "Daft Punk")));
        assert_eq!(article(&json!({}), "Q1", "fr"), None);

        let page = |text: &str| {
            json!({"query": {"pages": [
                {"extract": text, "fullurl": "https://fr.wikipedia.org/wiki/Daft_Punk"}
            ]}})
        };
        assert_eq!(introduction(&page("Un duo.\n")).unwrap().text, "Un duo.");
        assert_eq!(introduction(&page("")), None);
    }
}
