use serde::{Deserialize, Serialize};

use crate::countries::normalize_country;
use crate::data::db;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanonicalCategory {
    Local,
    News,
    Sports,
    RegionalSports,
    Movies,
    Entertainment,
    Kids,
    Discovery,
    Music,
    General,
}

impl CanonicalCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Local => "Local",
            Self::News => "News",
            Self::Sports => "Sports",
            Self::RegionalSports => "Regional Sports",
            Self::Movies => "Movies",
            Self::Entertainment => "Entertainment",
            Self::Kids => "Kids",
            Self::Discovery => "Discovery",
            Self::Music => "Music",
            Self::General => "General",
        }
    }

    pub fn sort_order(self) -> u8 {
        match self {
            Self::Local => 0,
            Self::News => 1,
            Self::Sports => 2,
            Self::RegionalSports => 3,
            Self::Movies => 4,
            Self::Entertainment => 5,
            Self::Kids => 6,
            Self::Discovery => 7,
            Self::Music => 8,
            Self::General => 9,
        }
    }

    fn from_code(code: char) -> Self {
        match code {
            'N' => Self::News,
            'S' => Self::Sports,
            'M' => Self::Movies,
            'E' => Self::Entertainment,
            'K' => Self::Kids,
            'D' => Self::Discovery,
            'U' => Self::Music,
            _ => Self::General,
        }
    }
}

pub fn canonical_category(
    country: &str,
    name: &str,
    provider_group: Option<&str>,
) -> CanonicalCategory {
    let lower_name = name.to_ascii_lowercase();
    let lower_group = provider_group.unwrap_or_default().to_ascii_lowercase();

    if is_regional_sports(&lower_name, &lower_group) {
        return CanonicalCategory::RegionalSports;
    }

    let cc = normalize_country(country);
    let key = norm_lookup_key(name);
    if !key.is_empty()
        && let Some(&code) = db().global_categories.get(&(cc, key))
    {
        return CanonicalCategory::from_code(code);
    }

    if let Some(cat) = classify_text(&lower_group) {
        return cat;
    }
    if let Some(cat) = classify_text(&lower_name) {
        return cat;
    }
    CanonicalCategory::General
}

fn is_regional_sports(name: &str, group: &str) -> bool {
    const RSN_TOKENS: &[&str] = &[
        "bally sports",
        "fanduel sports",
        "fanduel sn",
        "msg ",
        "msg+",
        "nesn",
        "masn",
        "sny",
        "yes network",
        "marquee sports",
        "chsn",
        "root sports",
        "space city home",
        "sportsnet pittsburgh",
        "monumental sports",
        "nbc sports bay",
        "nbc sports boston",
        "nbc sports california",
        "nbc sports chicago",
        "nbc sports philadelphia",
        "spectrum sportsnet",
        "altitude sports",
        "regional sports",
        "rsn",
    ];
    RSN_TOKENS
        .iter()
        .any(|tok| name.contains(tok) || group.contains(tok))
}

const CATEGORY_KEYWORDS: &[(CanonicalCategory, &[&str])] = &[
    (
        CanonicalCategory::Kids,
        &[
            "kids",
            "kid",
            "children",
            "infantil",
            "infantiles",
            "ninos",
            "niños",
            "cartoon",
            "cartoons",
            "disney",
            "nickelodeon",
            "nick",
            "junior",
            "jeunesse",
            "kinder",
            "bambini",
            "desenhos",
        ],
    ),
    (
        CanonicalCategory::Sports,
        &[
            "sport",
            "sports",
            "deporte",
            "deportes",
            "esporte",
            "esportes",
            "espn",
            "dazn",
            "bein",
            "tudn",
            "tyc",
            "nfl",
            "nba",
            "mlb",
            "nhl",
            "ufc",
            "boxing",
            "football",
            "futbol",
            "fútbol",
            "soccer",
            "golf",
            "tennis",
            "motorsport",
            "racing",
        ],
    ),
    (
        CanonicalCategory::News,
        &[
            "news",
            "noticias",
            "noticia",
            "info",
            "infos",
            "nachrichten",
            "notizie",
            "cnn",
            "msnbc",
            "cnbc",
            "bloomberg",
            "weather",
            "clima",
            "milenio",
            "forotv",
            "euronews",
        ],
    ),
    (
        CanonicalCategory::Movies,
        &[
            "movie",
            "movies",
            "cinema",
            "cine",
            "peliculas",
            "películas",
            "filmes",
            "filme",
            "film",
            "films",
            "hbo",
            "cinemax",
            "showtime",
            "starz",
            "mgm",
            "tcm",
            "hallmark",
            "golden",
            "depelicula",
        ],
    ),
    (
        CanonicalCategory::Discovery,
        &[
            "documentary",
            "documentaries",
            "documental",
            "documentales",
            "docu",
            "discovery",
            "history",
            "historia",
            "natgeo",
            "science",
            "ciencia",
            "nature",
            "animal",
            "cultura",
            "culture",
            "travel",
            "smithsonian",
        ],
    ),
    (
        CanonicalCategory::Music,
        &[
            "music", "musica", "música", "musik", "mtv", "vh1", "cmt", "stingray", "vevo",
            "bandamax", "telehit", "radio",
        ],
    ),
    (
        CanonicalCategory::Entertainment,
        &[
            "entertainment",
            "entretenimiento",
            "entretenimento",
            "divertissement",
            "unterhaltung",
            "intrattenimento",
            "series",
            "novelas",
            "telenovelas",
            "drama",
            "comedy",
            "comedia",
            "lifestyle",
            "reality",
            "food",
            "cooking",
            "general",
            "variedades",
            "nacional",
            "nacionales",
            "abierta",
        ],
    ),
];

fn classify_text(text: &str) -> Option<CanonicalCategory> {
    if text.is_empty() {
        return None;
    }
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    CATEGORY_KEYWORDS
        .iter()
        .find(|(_, list)| words.iter().any(|w| list.contains(w)))
        .map(|(cat, _)| *cat)
}

fn norm_lookup_key(name: &str) -> String {
    const NOISE: &[&str] = &[
        "hd", "fhd", "uhd", "sd", "hq", "4k", "8k", "hevc", "tv", "channel", "east", "west",
        "pacific", "plus", "live", "raw", "vip", "backup",
    ];
    let tail = name.rsplit('|').next().unwrap_or(name);
    let tail = tail.split_once(':').map_or(
        tail,
        |(head, rest)| {
            if head.trim().len() <= 5 { rest } else { tail }
        },
    );
    let mut cleaned = String::with_capacity(tail.len());
    let mut depth = 0usize;
    for ch in tail.chars() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => {
                if ch == '+' {
                    cleaned.push_str(" plus ");
                } else if ch == '&' {
                    cleaned.push_str(" and ");
                } else {
                    cleaned.push(ch.to_ascii_lowercase());
                }
            }
            _ => {}
        }
    }
    cleaned
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty() && !NOISE.contains(w))
        .collect()
}
