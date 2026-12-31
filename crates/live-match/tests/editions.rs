use live_match::{GuideIndex, Overrides, Resolution, candidates, resolve};
use live_model::Channel;
use live_xmltv::GuideChannel;

fn guide(id: &str, name: &str) -> GuideChannel {
    GuideChannel {
        id: id.to_owned(),
        names: vec![name.to_owned()],
        icon: None,
    }
}

fn channel(name: &str, id: &str) -> Channel {
    Channel {
        group: Some("USA | Family".to_owned()),
        tvg_id: Some(id.to_owned()),
        ..Channel::named("1", name)
    }
}

fn scheduled(guides: &[(&str, &str)]) -> GuideIndex {
    let mut index = GuideIndex::default();
    for &(id, name) in guides {
        index.add("linear", &guide(id, name));
        index.mark_scheduled(id);
    }
    index
}

const PACIFIC: (&str, &str) = ("Example.Movies.(Pacific).us2", "Example Movies (Pacific)");
const EAST: (&str, &str) = ("examplemovies.us", "Example Movies (E)");

fn assert_withheld(ch: &Channel, index: &GuideIndex) {
    let result = resolve(ch, index, &Overrides::default());
    assert!(
        !matches!(result, Resolution::Applied(_)),
        "applied an unsafe guide to {ch:?}: {result:?}"
    );
}

#[test]
fn alternate_country_labels_need_a_specific_station_and_an_exact_edition() {
    for (label, id, name) in [
        ("USA Network", "network.us", "Network"),
        ("USA News", "news.us", "News"),
        ("USA Action", "action.us", "Action"),
        ("USA ABC", "abc.us", "ABC"),
        ("USA 24", "24.us", "24"),
        (
            "USA Example News (Español)",
            "examplenews.us",
            "Example News",
        ),
        (
            "USA Example News",
            "examplenews.us",
            "Example News (Español)",
        ),
        ("USA Example TV News", "examplenews.us", "Example News"),
        ("USA Example TV News", "exampletvnews.us", "Example News"),
        ("USA Example News (+1)", "examplenews.us", "Example News"),
        ("USA Example News", "examplenews.us", "Example News (+1)"),
        (
            "USA Example News (Central)",
            "examplenews.us",
            "Example News",
        ),
        (
            "US: Example News - West East",
            "examplenewswest.us",
            "Example News Pacific",
        ),
        ("USA Example News [Alt]", "examplenews.us", "Example News"),
        ("USA Example News", "examplekids.us", "Example News"),
        ("USA Example News", "examplenews.ca", "Example News"),
        ("USA Example News", "examplenews.us", "Example News!"),
    ] {
        let index = scheduled(&[("public.us2", name)]);
        assert_withheld(&channel(label, id), &index);
    }
}

#[test]
fn a_shared_id_never_puts_east_programmes_on_the_west_channel() {
    for guides in [[EAST, PACIFIC], [PACIFIC, EAST]] {
        let index = scheduled(&guides);
        for (label, guide_id) in [
            ("USA Example Movies West", PACIFIC.0),
            ("USA Example Movies (W)", PACIFIC.0),
            ("US | Example Movies (W) HD", PACIFIC.0),
            ("USA Example Movies (E)", EAST.0),
            ("USA Example Movies East", EAST.0),
        ] {
            let ch = channel(label, EAST.0);
            let matches = candidates(&ch, &index);
            assert!(
                matches
                    .iter()
                    .all(|m| m.guide.id == guide_id && m.shift_hours == 0),
                "{label}: {matches:?}"
            );
            assert!(
                matches!(
                    resolve(&ch, &index, &Overrides::default()),
                    Resolution::Applied(_)
                ),
                "{label}"
            );
        }
    }
    let only_east = scheduled(&[EAST]);
    for name in ["USA Example Movies West", "US | Example Movies (W)"] {
        assert!(candidates(&channel(name, EAST.0), &only_east).is_empty());
    }
}

#[test]
fn corroborated_us_labels_select_the_scheduled_pacific_edition() {
    let index = scheduled(&[PACIFIC]);
    for name in [
        "USA Example Movies West",
        "US: Example Movies West",
        "USA: Example Movies Pacific HD",
        "|US| Example Movies (West)",
        "| USA | Example Movies West",
        "USA | Example Movies West",
    ] {
        let ch = channel(name, "examplemovieswest.us");
        let Resolution::Applied(m) = resolve(&ch, &index, &Overrides::default()) else {
            panic!("no guide applied for {name}");
        };
        assert_eq!(
            (m.guide.id.as_str(), m.shift_hours),
            (PACIFIC.0, 0),
            "{name}"
        );
    }
}
