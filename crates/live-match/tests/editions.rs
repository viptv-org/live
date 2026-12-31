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
