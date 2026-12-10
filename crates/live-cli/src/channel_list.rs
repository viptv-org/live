use live_model::Channel;

pub fn parse(text: &str) -> Vec<Channel> {
    let text = text.trim_start_matches('\u{feff}');
    if text.trim_start().starts_with("#EXTM3U") || text.contains("#EXTINF") {
        m3u(text)
    } else {
        text.lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .enumerate()
            .map(|(i, name)| Channel::named(i.to_string(), name))
            .collect()
    }
}

fn m3u(text: &str) -> Vec<Channel> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("#EXTINF:"))
        .enumerate()
        .map(|(i, info)| {
            let (attributes, name) = split_name(info);
            let name = Some(name.trim())
                .filter(|n| !n.is_empty())
                .or_else(|| attribute(attributes, "tvg-name"))
                .unwrap_or_default();
            Channel {
                id: i.to_string(),
                name: name.to_owned(),
                tvg_id: attribute(attributes, "tvg-id").map(str::to_owned),
                group: attribute(attributes, "group-title").map(str::to_owned),
            }
        })
        .collect()
}

fn split_name(info: &str) -> (&str, &str) {
    let mut quoted = false;
    for (i, c) in info.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => return (&info[..i], &info[i + 1..]),
            _ => {}
        }
    }
    (info, "")
}

fn attribute<'a>(attributes: &'a str, key: &str) -> Option<&'a str> {
    let start = attributes.find(&format!("{key}=\""))? + key.len() + 2;
    let len = attributes[start..].find('"')?;
    Some(attributes[start..start + len].trim()).filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn m3u_reads_names_and_attributes_and_drops_urls() {
        let channels = parse(concat!(
            "#EXTM3U\n",
            "#EXTINF:-1 tvg-id=\"News.us\" tvg-name=\"US | News\" group-title=\"US, News\",US | News\n",
            "http://example.invalid/1.ts\n",
            "#EXTINF:-1 tvg-id=\"\" tvg-name=\"NBA 08:\",\n",
            "http://example.invalid/2.ts\n",
        ));
        assert_eq!(
            channels,
            vec![
                Channel {
                    id: "0".into(),
                    name: "US | News".into(),
                    tvg_id: Some("News.us".into()),
                    group: Some("US, News".into()),
                },
                Channel::named("1", "NBA 08:"),
            ]
        );
    }

    #[test]
    fn plain_list_is_one_name_per_line() {
        assert_eq!(
            parse("\u{feff}NBA 08:\n\n# note\nUK | News\n"),
            vec![
                Channel::named("0", "NBA 08:"),
                Channel::named("1", "UK | News")
            ]
        );
    }
}
