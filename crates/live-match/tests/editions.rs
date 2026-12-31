use live_match::{GuideIndex, Overrides, Resolution, resolve};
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
