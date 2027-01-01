mod categories;
mod countries;
mod data;
mod geo;

use std::fmt;

use serde::{Deserialize, Serialize};

pub use categories::{CanonicalCategory, canonical_category};
pub use countries::{
    country_iso3, country_supports_postal, normalize_country, supported_country_name,
};
pub use geo::{
    haversine_miles, lookup_postal, nearest_postal, resolve_area_locals, uk_region_matches,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LocalScope {
    #[default]
    LocalMarket,
    Nearby {
        radius_miles: u16,
    },
    WholeState,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RegionSpec {
    pub country: String,
    #[serde(default)]
    pub postal_code: Option<String>,
    #[serde(default)]
    pub area_hint: Option<String>,
    #[serde(default)]
    pub local_scope: LocalScope,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostalLocation {
    pub country: String,
    pub postal_code: String,
    pub city: String,
    pub state_or_province: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalStation {
    pub call_sign: String,
    pub full_call_sign: String,
    pub virtual_channel: String,
    pub network: String,
    pub city: String,
    pub state_or_province: String,
    pub market: String,
    pub distance_miles: u16,
    pub in_contour: bool,
    pub primary_market: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationInfo {
    pub country: String,
    pub call_sign: String,
    pub full_call_sign: String,
    pub virtual_channel: String,
    pub network: String,
    pub city: String,
    pub state_or_province: String,
    pub market: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AreaLocalPlan {
    pub country: String,
    pub resolved_label: Option<String>,
    pub market: Option<String>,
    pub state_or_province: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub stations: Vec<LocalStation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegionError {
    UnsupportedCountry(String),
    UnknownPostalCode(String),
}

impl fmt::Display for RegionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedCountry(c) => write!(f, "unsupported country code: {c}"),
            Self::UnknownPostalCode(p) => write!(f, "unknown postal code: {p}"),
        }
    }
}

impl std::error::Error for RegionError {}

pub fn is_known_local_call_sign(country: &str, base_call: &str) -> bool {
    let call = base_call.trim().to_ascii_uppercase();
    match normalize_country(country).as_str() {
        "us" => data::db().us_station_index.contains_key(&call),
        "ca" => data::db().ca_station_index.contains_key(&call),
        _ => false,
    }
}

pub fn is_known_any_broadcast_call_sign(base_call: &str) -> bool {
    let call = base_call.trim().to_ascii_uppercase();
    data::db().us_station_index.contains_key(&call)
        || data::db().ca_station_index.contains_key(&call)
}

pub fn station_info(country: &str, base_call: &str) -> Option<StationInfo> {
    let call = base_call.trim().to_ascii_uppercase();
    match normalize_country(country).as_str() {
        "us" => {
            let idx = *data::db().us_station_index.get(&call)?;
            let s = &data::db().us_stations[idx];
            Some(StationInfo {
                country: "us".to_owned(),
                call_sign: s.call.clone(),
                full_call_sign: s.full_call.clone(),
                virtual_channel: s.virtual_channel.clone(),
                network: s.network.clone(),
                city: s.city.clone(),
                state_or_province: s.state.clone(),
                market: s.market.clone(),
            })
        }
        "ca" => {
            let idx = *data::db().ca_station_index.get(&call)?;
            let s = &data::db().ca_stations[idx];
            Some(StationInfo {
                country: "ca".to_owned(),
                call_sign: s.call.clone(),
                full_call_sign: s.full_call.clone(),
                virtual_channel: s.virtual_channel.clone(),
                network: s.network.clone(),
                city: s.city.clone(),
                state_or_province: s.province.clone(),
                market: format!("{}, {}", s.city, s.province),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rural_49036_resolves_grand_rapids_kalamazoo_primary_market_and_nearby_border_markets() {
        let local = resolve_area_locals(&RegionSpec {
            country: "us".to_owned(),
            postal_code: Some("49036".to_owned()),
            area_hint: None,
            local_scope: LocalScope::LocalMarket,
        });
        assert!(local.is_ok());
        let Ok(plan) = local else { return };
        let calls: Vec<&str> = plan.stations.iter().map(|s| s.call_sign.as_str()).collect();
        for required in ["WWMT", "WOOD", "WOTV", "WZZM", "WXMI", "WGVU"] {
            assert!(
                calls.contains(&required),
                "expected {required} in 49036 local market, got {calls:?}"
            );
        }

        let nearby = resolve_area_locals(&RegionSpec {
            country: "us".to_owned(),
            postal_code: Some("49036".to_owned()),
            area_hint: None,
            local_scope: LocalScope::Nearby { radius_miles: 65 },
        });
        assert!(nearby.is_ok());
        let Ok(near_plan) = nearby else { return };
        let near_calls: Vec<&str> = near_plan
            .stations
            .iter()
            .map(|s| s.call_sign.as_str())
            .collect();
        for border in ["WLNS", "WILX", "WANE", "WPTA", "WISE", "WSBT", "WNDU"] {
            assert!(
                near_calls.contains(&border),
                "expected border station {border} within 65 mi of 49036"
            );
        }
    }

    #[test]
    fn non_zcta_po_box_and_remote_rural_zip_both_resolve() {
        let nyc_po = resolve_area_locals(&RegionSpec {
            country: "us".to_owned(),
            postal_code: Some("10008".to_owned()),
            area_hint: None,
            local_scope: LocalScope::LocalMarket,
        });
        assert!(nyc_po.is_ok());
        let Ok(nyc) = nyc_po else { return };
        let nyc_calls: Vec<&str> = nyc.stations.iter().map(|s| s.call_sign.as_str()).collect();
        assert!(nyc_calls.contains(&"WCBS"));
        assert!(nyc_calls.contains(&"WNBC"));

        let remote = resolve_area_locals(&RegionSpec {
            country: "us".to_owned(),
            postal_code: Some("89049".to_owned()),
            area_hint: None,
            local_scope: LocalScope::LocalMarket,
        });
        assert!(remote.is_ok());
        let Ok(nv) = remote else { return };
        assert!(
            nv.stations.len() >= 4,
            "remote rural ZIP must still fill Big-4/PBS"
        );
    }

    #[test]
    fn canada_toronto_fsa_resolves_canadian_call_signs() {
        let plan = resolve_area_locals(&RegionSpec {
            country: "ca".to_owned(),
            postal_code: Some("M5V 3L9".to_owned()),
            area_hint: None,
            local_scope: LocalScope::LocalMarket,
        });
        assert!(plan.is_ok());
        let Ok(toronto) = plan else { return };
        let calls: Vec<&str> = toronto
            .stations
            .iter()
            .map(|s| s.call_sign.as_str())
            .collect();
        assert!(calls.contains(&"CBLT"), "got {calls:?}");
        assert!(calls.contains(&"CFTO"), "got {calls:?}");
    }

    #[test]
    fn mexico_and_uk_resolve_cleanly_without_us_postal_requirement() {
        let mx = resolve_area_locals(&RegionSpec {
            country: "MX".to_owned(),
            postal_code: None,
            area_hint: None,
            local_scope: LocalScope::LocalMarket,
        });
        assert!(mx.is_ok());
        let Ok(mx_plan) = mx else { return };
        assert_eq!(mx_plan.country, "mx");
        assert_eq!(mx_plan.resolved_label.as_deref(), Some("Mexico"));

        assert_eq!(
            uk_region_matches("London", "UK | BBC One London HD"),
            Some(true)
        );
        assert_eq!(
            uk_region_matches("London", "UK | BBC One Scotland HD"),
            Some(false)
        );
        assert_eq!(uk_region_matches("London", "UK | Sky News HD"), None);
    }

    #[test]
    fn canonical_category_handles_english_spanish_rsn_and_global_index() {
        assert_eq!(
            canonical_category("mx", "MX | TUDN HD", Some("MEXICO DEPORTES")),
            CanonicalCategory::Sports
        );
        assert_eq!(
            canonical_category("us", "US | FanDuel Sports Detroit", Some("US Sports")),
            CanonicalCategory::RegionalSports
        );
        assert_eq!(
            canonical_category("mx", "MX | Golden Premier", Some("MEXICO CINE")),
            CanonicalCategory::Movies
        );
        assert_eq!(
            canonical_category("us", "US | Cartoon Network", None),
            CanonicalCategory::Kids
        );
    }

    #[test]
    fn known_call_signs_include_wood_wise_and_canadian_cblt() {
        assert!(is_known_local_call_sign("us", "WOOD"));
        assert!(is_known_local_call_sign("us", "WISE"));
        assert!(is_known_local_call_sign("ca", "CBLT"));
        assert!(!is_known_local_call_sign("us", "ESPN"));
    }
}
