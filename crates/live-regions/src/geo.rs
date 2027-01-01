use std::collections::{HashMap, HashSet};

use crate::countries::{normalize_country, supported_country_name};
use crate::data::{ContourPoly, UsStationRow, db};
use crate::{AreaLocalPlan, LocalScope, LocalStation, PostalLocation, RegionError, RegionSpec};

const CORE_NETWORKS: &[&str] = &[
    "ABC",
    "CBS",
    "NBC",
    "FOX",
    "CW",
    "PBS",
    "MYNET",
    "MYNETWORK",
    "ION",
    "UNIVISION",
    "TELEMUNDO",
];

const BIG4_AND_PBS: &[&str] = &["ABC", "CBS", "NBC", "FOX", "PBS"];

pub fn haversine_miles(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const EARTH_RADIUS_MILES: f64 = 3958.7613;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_MILES * a.sqrt().min(1.0).asin()
}

#[allow(clippy::cast_possible_truncation)]
fn to_millideg(val: f64) -> i32 {
    (val * 1000.0).round() as i32
}

fn point_in_contour(lat_m: i32, lon_m: i32, contour: &ContourPoly) -> bool {
    if lat_m < contour.min_lat
        || lat_m > contour.max_lat
        || lon_m < contour.min_lon
        || lon_m > contour.max_lon
    {
        return false;
    }
    let lat = f64::from(lat_m);
    let lon = f64::from(lon_m);
    let pts = &contour.points;
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let yi = f64::from(pts[i][0]);
        let xi = f64::from(pts[i][1]);
        let yj = f64::from(pts[j][0]);
        let xj = f64::from(pts[j][1]);
        let crosses = (yi > lat) != (yj > lat);
        if crosses && lon < (xj - xi) * (lat - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn lookup_postal(country: &str, postal_code: &str) -> Option<PostalLocation> {
    let cc = normalize_country(country);
    match cc.as_str() {
        "us" => {
            let digits: String = postal_code
                .chars()
                .filter(char::is_ascii_digit)
                .take(5)
                .collect();
            (digits.len() == 5)
                .then(|| db().us_zips.get(&digits).cloned())
                .flatten()
        }
        "ca" => {
            let fsa: String = postal_code
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .take(3)
                .collect::<String>()
                .to_ascii_uppercase();
            (fsa.len() == 3)
                .then(|| db().ca_fsas.get(&fsa).cloned())
                .flatten()
        }
        _ => None,
    }
}

pub fn nearest_postal(country: &str, lat: f64, lon: f64) -> Option<PostalLocation> {
    let cc = normalize_country(country);
    let table = match cc.as_str() {
        "us" => &db().us_zips,
        "ca" => &db().ca_fsas,
        _ => return None,
    };
    table
        .values()
        .min_by(|a, b| {
            let da = haversine_miles(lat, lon, a.latitude, a.longitude);
            let db_dist = haversine_miles(lat, lon, b.latitude, b.longitude);
            da.total_cmp(&db_dist)
        })
        .cloned()
}

pub fn resolve_area_locals(spec: &RegionSpec) -> Result<AreaLocalPlan, RegionError> {
    let cc = normalize_country(&spec.country);
    if cc.len() != 2 || !cc.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(RegionError::UnsupportedCountry(spec.country.clone()));
    }
    match cc.as_str() {
        "us" => resolve_us(spec),
        "ca" => resolve_ca(spec),
        "uk" => Ok(resolve_uk(spec)),
        _ => Ok(resolve_other(&cc, spec)),
    }
}

fn resolve_us_location(spec: &RegionSpec) -> Result<Option<PostalLocation>, RegionError> {
    if let Some(postal) = spec
        .postal_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return lookup_postal("us", postal)
            .map(Some)
            .ok_or_else(|| RegionError::UnknownPostalCode(postal.to_owned()));
    }
    Ok(spec
        .area_hint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(resolve_us_hint))
}

fn resolve_us(spec: &RegionSpec) -> Result<AreaLocalPlan, RegionError> {
    let Some(loc) = resolve_us_location(spec)? else {
        if let Some(state_code) = spec
            .area_hint
            .as_deref()
            .and_then(parse_us_state_code)
            .map(str::to_owned)
        {
            return Ok(build_us_state_plan(&state_code, None, None));
        }
        return Ok(AreaLocalPlan {
            country: "us".to_owned(),
            resolved_label: Some("United States".to_owned()),
            market: None,
            state_or_province: None,
            latitude: None,
            longitude: None,
            stations: Vec::new(),
        });
    };

    if spec.local_scope == LocalScope::WholeState && !loc.state_or_province.is_empty() {
        let label = format_location_label(&loc);
        return Ok(build_us_state_plan(
            &loc.state_or_province,
            Some(label),
            Some((loc.latitude, loc.longitude)),
        ));
    }

    let data = db();
    let lat_m = to_millideg(loc.latitude);
    let lon_m = to_millideg(loc.longitude);
    let in_contour: HashSet<&str> = data
        .us_contours
        .iter()
        .filter(|c| point_in_contour(lat_m, lon_m, c))
        .map(|c| c.call.as_str())
        .collect();

    let primary_market = choose_primary_us_market(
        &data.us_stations,
        &in_contour,
        loc.latitude,
        loc.longitude,
        &loc.state_or_province,
    );

    let mut selected = collect_us_stations(
        &data.us_stations,
        &in_contour,
        &loc,
        primary_market.as_deref(),
        spec.local_scope,
    );
    sort_local_stations(&mut selected);
    Ok(AreaLocalPlan {
        country: "us".to_owned(),
        resolved_label: Some(format_location_label(&loc)),
        market: primary_market,
        state_or_province: (!loc.state_or_province.is_empty()).then_some(loc.state_or_province),
        latitude: Some(loc.latitude),
        longitude: Some(loc.longitude),
        stations: selected,
    })
}

fn collect_us_stations(
    stations: &[UsStationRow],
    in_contour: &HashSet<&str>,
    loc: &PostalLocation,
    primary_market: Option<&str>,
    scope: LocalScope,
) -> Vec<LocalStation> {
    let mut selected: Vec<LocalStation> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    if let Some(market) = primary_market {
        for st in stations {
            if st.market.eq_ignore_ascii_case(market) && is_full_or_class_a(&st.service) {
                let dist = rounded_miles(loc.latitude, loc.longitude, st.lat, st.lon);
                let inside = in_contour.contains(st.call.as_str());
                if seen.insert(st.call.clone()) {
                    selected.push(to_us_local_station(st, dist, inside, true));
                }
            }
        }
    }

    if let LocalScope::Nearby { radius_miles } = scope {
        let radius = radius_miles.clamp(15, 250);
        for st in stations {
            if !is_full_or_class_a(&st.service) || seen.contains(&st.call) {
                continue;
            }
            let dist = rounded_miles(loc.latitude, loc.longitude, st.lat, st.lon);
            let inside = in_contour.contains(st.call.as_str());
            if (inside || dist <= radius) && seen.insert(st.call.clone()) {
                let is_primary = primary_market
                    .is_some_and(|m| !m.is_empty() && st.market.eq_ignore_ascii_case(m));
                selected.push(to_us_local_station(st, dist, inside, is_primary));
            }
        }
    }

    fill_missing_big4_pbs(stations, in_contour, loc, &mut selected, &mut seen);
    selected
}

fn build_us_state_plan(
    state: &str,
    label: Option<String>,
    coords: Option<(f64, f64)>,
) -> AreaLocalPlan {
    let mut stations: Vec<LocalStation> = db()
        .us_stations
        .iter()
        .filter(|s| s.state.eq_ignore_ascii_case(state) && is_full_or_class_a(&s.service))
        .map(|s| {
            let dist = coords.map_or(0, |(la, lo)| rounded_miles(la, lo, s.lat, s.lon));
            to_us_local_station(s, dist, false, true)
        })
        .collect();
    sort_local_stations(&mut stations);
    AreaLocalPlan {
        country: "us".to_owned(),
        resolved_label: Some(label.unwrap_or_else(|| format!("{state}, US"))),
        market: None,
        state_or_province: Some(state.to_ascii_uppercase()),
        latitude: coords.map(|(la, _)| la),
        longitude: coords.map(|(_, lo)| lo),
        stations,
    }
}

fn choose_primary_us_market(
    stations: &[UsStationRow],
    in_contour: &HashSet<&str>,
    lat: f64,
    lon: f64,
    state: &str,
) -> Option<String> {
    let mut scores: HashMap<String, (i64, &str)> = HashMap::new();
    for st in stations {
        if st.market.is_empty() || !is_full_or_class_a(&st.service) {
            continue;
        }
        if !in_contour.contains(st.call.as_str()) {
            continue;
        }
        let mut weight: i64 = if has_core_network(&st.network) { 10 } else { 4 };
        if st.service == "DTV" || st.service == "DTS" {
            weight += 4;
        }
        if !state.is_empty() && st.state.eq_ignore_ascii_case(state) {
            weight += 6;
        }
        let key = st.market.to_ascii_uppercase();
        scores
            .entry(key)
            .and_modify(|(total, label)| {
                *total += weight;
                if label.chars().all(|c| !c.is_ascii_lowercase())
                    && st.market.chars().any(|c| c.is_ascii_lowercase())
                {
                    *label = st.market.as_str();
                }
            })
            .or_insert((weight, st.market.as_str()));
    }

    if let Some((_, (_, label))) = scores
        .into_iter()
        .max_by(|(m1, (s1, _)), (m2, (s2, _))| s1.cmp(s2).then_with(|| m2.cmp(m1)))
    {
        return Some(label.to_owned());
    }

    // Remote ZCTAs outside every NLSC contour: score nearest stations within 150 miles.
    let mut fallback: HashMap<String, (i64, &str)> = HashMap::new();
    for st in stations {
        if st.market.is_empty() || !is_full_or_class_a(&st.service) {
            continue;
        }
        let dist = rounded_miles(lat, lon, st.lat, st.lon);
        if dist > 150 {
            continue;
        }
        let mut weight = i64::from(160u16.saturating_sub(dist));
        if has_core_network(&st.network) {
            weight += 40;
        }
        if !state.is_empty() && st.state.eq_ignore_ascii_case(state) {
            weight += 50;
        }
        let key = st.market.to_ascii_uppercase();
        fallback
            .entry(key)
            .and_modify(|(total, label)| {
                *total += weight;
                if label.chars().all(|c| !c.is_ascii_lowercase())
                    && st.market.chars().any(|c| c.is_ascii_lowercase())
                {
                    *label = st.market.as_str();
                }
            })
            .or_insert((weight, st.market.as_str()));
    }
    if let Some((_, (_, label))) = fallback
        .into_iter()
        .max_by(|(m1, (s1, _)), (m2, (s2, _))| s1.cmp(s2).then_with(|| m2.cmp(m1)))
    {
        return Some(label.to_owned());
    }

    stations
        .iter()
        .filter(|s| !s.market.is_empty() && is_full_or_class_a(&s.service))
        .min_by(|a, b| {
            haversine_miles(lat, lon, a.lat, a.lon)
                .total_cmp(&haversine_miles(lat, lon, b.lat, b.lon))
        })
        .map(|s| s.market.clone())
}

fn fill_missing_big4_pbs(
    stations: &[UsStationRow],
    in_contour: &HashSet<&str>,
    loc: &PostalLocation,
    selected: &mut Vec<LocalStation>,
    seen: &mut HashSet<String>,
) {
    let mut covered: HashSet<&'static str> = HashSet::new();
    for st in selected.iter() {
        for &net in BIG4_AND_PBS {
            if network_contains(&st.network, net) {
                covered.insert(net);
            }
        }
    }
    for &net in BIG4_AND_PBS {
        if covered.contains(net) {
            continue;
        }
        let best = stations
            .iter()
            .filter(|s| {
                is_full_or_class_a(&s.service)
                    && !seen.contains(&s.call)
                    && network_contains(&s.network, net)
            })
            .min_by_key(|s| {
                let inside = in_contour.contains(s.call.as_str());
                let same_state = !loc.state_or_province.is_empty()
                    && s.state.eq_ignore_ascii_case(&loc.state_or_province);
                let dist = rounded_miles(loc.latitude, loc.longitude, s.lat, s.lon);
                let tier: u8 = if inside {
                    0
                } else if dist <= 65 {
                    1
                } else if dist <= 120 {
                    2
                } else {
                    3
                };
                (tier, u8::from(!same_state), dist)
            });
        if let Some(st) = best
            && seen.insert(st.call.clone())
        {
            let dist = rounded_miles(loc.latitude, loc.longitude, st.lat, st.lon);
            let inside = in_contour.contains(st.call.as_str());
            selected.push(to_us_local_station(st, dist, inside, false));
            covered.insert(net);
        }
    }
}

fn resolve_ca(spec: &RegionSpec) -> Result<AreaLocalPlan, RegionError> {
    let loc = if let Some(postal) = spec
        .postal_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(
            lookup_postal("ca", postal)
                .ok_or_else(|| RegionError::UnknownPostalCode(postal.to_owned()))?,
        )
    } else if let Some(hint) = spec
        .area_hint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        resolve_ca_hint(hint)
    } else {
        None
    };

    let Some(loc) = loc else {
        return Ok(AreaLocalPlan {
            country: "ca".to_owned(),
            resolved_label: Some("Canada".to_owned()),
            market: None,
            state_or_province: None,
            latitude: None,
            longitude: None,
            stations: Vec::new(),
        });
    };

    let max_miles: u16 = match spec.local_scope {
        LocalScope::LocalMarket => 75,
        LocalScope::Nearby { radius_miles } => radius_miles.clamp(25, 250),
        LocalScope::WholeState => u16::MAX,
    };

    let mut by_call: HashMap<&str, LocalStation> = HashMap::new();
    for st in &db().ca_stations {
        let dist = rounded_miles(loc.latitude, loc.longitude, st.lat, st.lon);
        let in_scope = if spec.local_scope == LocalScope::WholeState {
            st.province.eq_ignore_ascii_case(&loc.state_or_province)
        } else {
            dist <= max_miles
        };
        if !in_scope {
            continue;
        }
        let candidate = LocalStation {
            call_sign: st.call.clone(),
            full_call_sign: st.full_call.clone(),
            virtual_channel: st.virtual_channel.clone(),
            network: st.network.clone(),
            city: st.city.clone(),
            state_or_province: st.province.clone(),
            market: format!("{}, {}", st.city, st.province),
            distance_miles: dist,
            in_contour: dist <= 55,
            primary_market: st.province.eq_ignore_ascii_case(&loc.state_or_province) && dist <= 75,
        };
        by_call
            .entry(st.call.as_str())
            .and_modify(|existing| {
                if candidate.distance_miles < existing.distance_miles {
                    *existing = candidate.clone();
                }
            })
            .or_insert(candidate);
    }

    if by_call.is_empty() {
        for st in &db().ca_stations {
            if st.province.eq_ignore_ascii_case(&loc.state_or_province) {
                let dist = rounded_miles(loc.latitude, loc.longitude, st.lat, st.lon);
                by_call.entry(st.call.as_str()).or_insert(LocalStation {
                    call_sign: st.call.clone(),
                    full_call_sign: st.full_call.clone(),
                    virtual_channel: st.virtual_channel.clone(),
                    network: st.network.clone(),
                    city: st.city.clone(),
                    state_or_province: st.province.clone(),
                    market: format!("{}, {}", st.city, st.province),
                    distance_miles: dist,
                    in_contour: false,
                    primary_market: true,
                });
            }
        }
    }

    let mut stations: Vec<LocalStation> = by_call.into_values().collect();
    sort_local_stations(&mut stations);

    Ok(AreaLocalPlan {
        country: "ca".to_owned(),
        resolved_label: Some(format_location_label(&loc)),
        market: Some(format!("{}, {}", loc.city, loc.state_or_province)),
        state_or_province: (!loc.state_or_province.is_empty()).then_some(loc.state_or_province),
        latitude: Some(loc.latitude),
        longitude: Some(loc.longitude),
        stations,
    })
}

fn resolve_uk(spec: &RegionSpec) -> AreaLocalPlan {
    let hint = spec
        .area_hint
        .as_deref()
        .or(spec.postal_code.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(canonical_uk_region);
    let label = hint
        .as_deref()
        .map_or_else(|| "United Kingdom".to_owned(), |r| format!("{r}, UK"));
    AreaLocalPlan {
        country: "uk".to_owned(),
        resolved_label: Some(label),
        market: hint,
        state_or_province: None,
        latitude: None,
        longitude: None,
        stations: Vec::new(),
    }
}

fn resolve_other(cc: &str, spec: &RegionSpec) -> AreaLocalPlan {
    let country_name = supported_country_name(cc).unwrap_or(cc);
    let hint = spec
        .area_hint
        .as_deref()
        .or(spec.postal_code.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let label = hint.map_or_else(
        || country_name.to_owned(),
        |h| format!("{h}, {country_name}"),
    );
    AreaLocalPlan {
        country: cc.to_owned(),
        resolved_label: Some(label),
        market: hint.map(str::to_owned),
        state_or_province: None,
        latitude: None,
        longitude: None,
        stations: Vec::new(),
    }
}

pub fn uk_region_matches(area_hint: &str, channel_name: &str) -> Option<bool> {
    let lower = channel_name.to_ascii_lowercase();
    let is_regional_broadcaster = lower.contains("bbc one")
        || lower.contains("bbc 1")
        || lower.contains("bbc two")
        || lower.contains("bbc 2")
        || lower.contains("itv1")
        || lower.contains("itv 1")
        || lower.contains("stv");
    if !is_regional_broadcaster {
        return None;
    }
    let found_region = UK_REGIONS
        .iter()
        .find(|(_, aliases)| aliases.iter().any(|alias| lower.contains(alias)))
        .map(|(canonical, _)| *canonical)?;
    let target = canonical_uk_region(area_hint);
    Some(found_region.eq_ignore_ascii_case(&target))
}

fn canonical_uk_region(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    if let Some((canonical, _)) = UK_REGIONS.iter().find(|(c, aliases)| {
        c.eq_ignore_ascii_case(&lower) || aliases.iter().any(|a| lower.contains(a))
    }) {
        return (*canonical).to_owned();
    }
    // Common UK postcode area prefixes
    let prefix: String = lower
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    match prefix.as_str() {
        "e" | "ec" | "n" | "nw" | "se" | "sw" | "w" | "wc" | "tw" | "kt" | "cr" | "br" | "en"
        | "ha" | "ig" | "rm" | "sm" | "ub" => "London".to_owned(),
        "eh" | "g" | "ab" | "dd" | "fk" | "iv" | "ka" | "kw" | "ky" | "ml" | "pa" | "ph" | "td"
        | "ze" | "hs" => "Scotland".to_owned(),
        "cf" | "ll" | "np" | "sa" | "sy" => "Wales".to_owned(),
        "bt" => "Northern Ireland".to_owned(),
        "m" | "l" | "bl" | "ol" | "pr" | "sk" | "wa" | "wn" | "ch" | "fy" | "la" | "bb" => {
            "North West".to_owned()
        }
        "b" | "cv" | "dy" | "wr" | "ws" | "wv" | "st" | "tf" | "hr" => "West Midlands".to_owned(),
        "ls" | "bd" | "hx" | "hd" | "wf" | "s" | "dn" | "hu" | "yo" => "Yorkshire".to_owned(),
        "ne" | "sr" | "dh" | "ts" | "dl" => "North East".to_owned(),
        "bs" | "ba" | "ex" | "pl" | "tq" | "tr" | "ta" | "dt" | "gl" => "South West".to_owned(),
        _ => raw.trim().to_owned(),
    }
}

const UK_REGIONS: &[(&str, &[&str])] = &[
    ("London", &["london"]),
    ("Scotland", &["scotland", "glasgow", "edinburgh", "stv"]),
    ("Wales", &["wales", "cardiff", "cymru"]),
    (
        "Northern Ireland",
        &["northern ireland", "ni", "belfast", "utv"],
    ),
    (
        "North West",
        &["north west", "granada", "manchester", "liverpool"],
    ),
    (
        "North East",
        &["north east", "tyne tees", "newcastle", "cumbria"],
    ),
    (
        "Yorkshire",
        &["yorkshire", "leeds", "sheffield", "lincolnshire"],
    ),
    (
        "West Midlands",
        &["west midlands", "midlands", "central", "birmingham"],
    ),
    (
        "East Midlands",
        &["east midlands", "nottingham", "leicester"],
    ),
    ("East", &["east", "anglia", "norwich", "cambridge"]),
    ("South", &["south", "meridian", "southampton", "oxford"]),
    ("South East", &["south east", "kent", "sussex", "brighton"]),
    (
        "South West",
        &[
            "south west",
            "westcountry",
            "bristol",
            "plymouth",
            "channel islands",
        ],
    ),
];

fn resolve_us_hint(hint: &str) -> Option<PostalLocation> {
    let trimmed = hint.trim();
    if let Some((city_part, state_part)) = trimmed.split_once(',') {
        let city = city_part.trim().to_ascii_lowercase();
        let state = parse_us_state_code(state_part.trim())?;
        return db()
            .us_zips
            .values()
            .find(|z| {
                z.state_or_province.eq_ignore_ascii_case(state)
                    && z.city.to_ascii_lowercase() == city
            })
            .cloned();
    }
    let lower = trimmed.to_ascii_lowercase();
    db().us_zips
        .values()
        .find(|z| z.city.to_ascii_lowercase() == lower)
        .cloned()
}

fn resolve_ca_hint(hint: &str) -> Option<PostalLocation> {
    let trimmed = hint.trim();
    if let Some((city_part, prov_part)) = trimmed.split_once(',') {
        let city = city_part.trim().to_ascii_lowercase();
        let prov = prov_part.trim().to_ascii_uppercase();
        return db()
            .ca_fsas
            .values()
            .find(|z| {
                z.state_or_province.eq_ignore_ascii_case(&prov)
                    && z.city.to_ascii_lowercase().contains(&city)
            })
            .cloned();
    }
    let lower = trimmed.to_ascii_lowercase();
    db().ca_fsas
        .values()
        .find(|z| z.city.to_ascii_lowercase().contains(&lower))
        .cloned()
}

fn parse_us_state_code(raw: &str) -> Option<&'static str> {
    let upper = raw.trim().to_ascii_uppercase();
    US_STATES
        .iter()
        .find(|(code, name)| *code == upper || name.eq_ignore_ascii_case(raw.trim()))
        .map(|(code, _)| *code)
}

fn is_full_or_class_a(service: &str) -> bool {
    matches!(service, "DTV" | "DTS" | "DCA")
}

fn has_core_network(network: &str) -> bool {
    let upper = network.to_ascii_uppercase();
    CORE_NETWORKS
        .iter()
        .any(|net| network_contains(&upper, net))
}

fn network_contains(network: &str, needle: &str) -> bool {
    network
        .to_ascii_uppercase()
        .split(|c: char| !c.is_ascii_alphabetic())
        .any(|tok| tok == needle)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rounded_miles(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> u16 {
    haversine_miles(lat1, lon1, lat2, lon2)
        .round()
        .clamp(0.0, f64::from(u16::MAX)) as u16
}

fn to_us_local_station(
    st: &UsStationRow,
    distance_miles: u16,
    in_contour: bool,
    primary_market: bool,
) -> LocalStation {
    LocalStation {
        call_sign: st.call.clone(),
        full_call_sign: st.full_call.clone(),
        virtual_channel: st.virtual_channel.clone(),
        network: st.network.clone(),
        city: st.city.clone(),
        state_or_province: st.state.clone(),
        market: st.market.clone(),
        distance_miles,
        in_contour,
        primary_market,
    }
}

fn sort_local_stations(stations: &mut [LocalStation]) {
    stations.sort_by(|a, b| {
        b.primary_market
            .cmp(&a.primary_market)
            .then_with(|| b.in_contour.cmp(&a.in_contour))
            .then_with(|| a.distance_miles.cmp(&b.distance_miles))
            .then_with(|| a.call_sign.cmp(&b.call_sign))
    });
}

fn format_location_label(loc: &PostalLocation) -> String {
    if !loc.city.is_empty() && !loc.state_or_province.is_empty() {
        format!(
            "{}, {} {}",
            loc.city, loc.state_or_province, loc.postal_code
        )
    } else if !loc.state_or_province.is_empty() {
        format!("{} {}", loc.state_or_province, loc.postal_code)
    } else {
        loc.postal_code.clone()
    }
}

const US_STATES: &[(&str, &str)] = &[
    ("AL", "Alabama"),
    ("AK", "Alaska"),
    ("AZ", "Arizona"),
    ("AR", "Arkansas"),
    ("CA", "California"),
    ("CO", "Colorado"),
    ("CT", "Connecticut"),
    ("DE", "Delaware"),
    ("DC", "District of Columbia"),
    ("FL", "Florida"),
    ("GA", "Georgia"),
    ("HI", "Hawaii"),
    ("ID", "Idaho"),
    ("IL", "Illinois"),
    ("IN", "Indiana"),
    ("IA", "Iowa"),
    ("KS", "Kansas"),
    ("KY", "Kentucky"),
    ("LA", "Louisiana"),
    ("ME", "Maine"),
    ("MD", "Maryland"),
    ("MA", "Massachusetts"),
    ("MI", "Michigan"),
    ("MN", "Minnesota"),
    ("MS", "Mississippi"),
    ("MO", "Missouri"),
    ("MT", "Montana"),
    ("NE", "Nebraska"),
    ("NV", "Nevada"),
    ("NH", "New Hampshire"),
    ("NJ", "New Jersey"),
    ("NM", "New Mexico"),
    ("NY", "New York"),
    ("NC", "North Carolina"),
    ("ND", "North Dakota"),
    ("OH", "Ohio"),
    ("OK", "Oklahoma"),
    ("OR", "Oregon"),
    ("PA", "Pennsylvania"),
    ("PR", "Puerto Rico"),
    ("RI", "Rhode Island"),
    ("SC", "South Carolina"),
    ("SD", "South Dakota"),
    ("TN", "Tennessee"),
    ("TX", "Texas"),
    ("UT", "Utah"),
    ("VT", "Vermont"),
    ("VA", "Virginia"),
    ("WA", "Washington"),
    ("WV", "West Virginia"),
    ("WI", "Wisconsin"),
    ("WY", "Wyoming"),
];
