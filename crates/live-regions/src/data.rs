use std::collections::HashMap;
use std::io::Read;
use std::sync::LazyLock;

use flate2::read::GzDecoder;
use serde::Deserialize;

use crate::PostalLocation;

const US_ZIPS_GZ: &[u8] = include_bytes!("../data/us_zips.tsv.gz");
const US_STATIONS_GZ: &[u8] = include_bytes!("../data/us_stations.json.gz");
const US_CONTOURS_GZ: &[u8] = include_bytes!("../data/us_contours.json.gz");
const CA_FSAS_GZ: &[u8] = include_bytes!("../data/ca_fsas.tsv.gz");
const CA_STATIONS_GZ: &[u8] = include_bytes!("../data/ca_stations.json.gz");
const GLOBAL_CATEGORIES_GZ: &[u8] = include_bytes!("../data/global_categories.tsv.gz");

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct UsStationRow {
    #[serde(rename = "c")]
    pub call: String,
    #[serde(rename = "f")]
    pub full_call: String,
    #[serde(rename = "s")]
    pub service: String,
    #[serde(rename = "v")]
    pub virtual_channel: String,
    #[serde(rename = "n")]
    pub network: String,
    #[serde(rename = "d")]
    pub market: String,
    #[serde(rename = "ci")]
    pub city: String,
    #[serde(rename = "st")]
    pub state: String,
    #[serde(rename = "la")]
    pub lat: f64,
    #[serde(rename = "lo")]
    pub lon: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct CaStationRow {
    #[serde(rename = "c")]
    pub call: String,
    #[serde(rename = "f")]
    pub full_call: String,
    #[serde(rename = "v")]
    pub virtual_channel: String,
    #[serde(rename = "n")]
    pub network: String,
    #[serde(rename = "ci")]
    pub city: String,
    #[serde(rename = "st")]
    pub province: String,
    #[serde(rename = "la")]
    pub lat: f64,
    #[serde(rename = "lo")]
    pub lon: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct ContourPoly {
    pub call: String,
    pub min_lat: i32,
    pub max_lat: i32,
    pub min_lon: i32,
    pub max_lon: i32,
    pub points: Vec<[i32; 2]>,
}

pub(crate) struct RegionDb {
    pub us_zips: HashMap<String, PostalLocation>,
    pub us_stations: Vec<UsStationRow>,
    pub us_station_index: HashMap<String, usize>,
    pub us_contours: Vec<ContourPoly>,
    pub ca_fsas: HashMap<String, PostalLocation>,
    pub ca_stations: Vec<CaStationRow>,
    pub ca_station_index: HashMap<String, usize>,
    pub global_categories: HashMap<(String, String), char>,
}

static DB: LazyLock<RegionDb> = LazyLock::new(RegionDb::load);

pub(crate) fn db() -> &'static RegionDb {
    &DB
}

fn gunzip_to_string(bytes: &[u8]) -> String {
    let mut decoder = GzDecoder::new(bytes);
    let mut out = String::new();
    let _ = decoder.read_to_string(&mut out);
    out
}

fn parse_postals(tsv: &str, country: &str) -> HashMap<String, PostalLocation> {
    let mut map = HashMap::new();
    for line in tsv.lines() {
        let mut parts = line.split('\t');
        let (Some(code), Some(city), Some(state), Some(lat_s), Some(lon_s)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            continue;
        };
        let (Ok(lat), Ok(lon)) = (lat_s.parse::<f64>(), lon_s.parse::<f64>()) else {
            continue;
        };
        map.insert(
            code.to_owned(),
            PostalLocation {
                country: country.to_owned(),
                postal_code: code.to_owned(),
                city: city.to_owned(),
                state_or_province: state.to_owned(),
                latitude: lat,
                longitude: lon,
            },
        );
    }
    map
}

impl RegionDb {
    fn load() -> Self {
        let us_zips = parse_postals(&gunzip_to_string(US_ZIPS_GZ), "us");
        let ca_fsas = parse_postals(&gunzip_to_string(CA_FSAS_GZ), "ca");

        let us_stations: Vec<UsStationRow> =
            serde_json::from_str(&gunzip_to_string(US_STATIONS_GZ)).unwrap_or_default();
        let us_station_index = us_stations
            .iter()
            .enumerate()
            .map(|(i, s)| (s.call.clone(), i))
            .collect();

        let raw_contours: Vec<(String, Vec<[i32; 2]>)> =
            serde_json::from_str(&gunzip_to_string(US_CONTOURS_GZ)).unwrap_or_default();
        let mut us_contours = Vec::with_capacity(raw_contours.len());
        for (call, points) in raw_contours {
            if points.len() < 3 {
                continue;
            }
            let (mut min_lat, mut max_lat) = (i32::MAX, i32::MIN);
            let (mut min_lon, mut max_lon) = (i32::MAX, i32::MIN);
            for [la, lo] in &points {
                min_lat = min_lat.min(*la);
                max_lat = max_lat.max(*la);
                min_lon = min_lon.min(*lo);
                max_lon = max_lon.max(*lo);
            }
            us_contours.push(ContourPoly {
                call,
                min_lat,
                max_lat,
                min_lon,
                max_lon,
                points,
            });
        }

        let ca_stations: Vec<CaStationRow> =
            serde_json::from_str(&gunzip_to_string(CA_STATIONS_GZ)).unwrap_or_default();
        let mut ca_station_index = HashMap::new();
        for (i, s) in ca_stations.iter().enumerate() {
            ca_station_index.entry(s.call.clone()).or_insert(i);
        }

        let mut global_categories = HashMap::new();
        for line in gunzip_to_string(GLOBAL_CATEGORIES_GZ).lines() {
            let mut parts = line.split('\t');
            let (Some(cc), Some(key), Some(cat)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            if let Some(code) = cat.chars().next() {
                global_categories.insert((cc.to_owned(), key.to_owned()), code);
            }
        }

        Self {
            us_zips,
            us_stations,
            us_station_index,
            us_contours,
            ca_fsas,
            ca_stations,
            ca_station_index,
            global_categories,
        }
    }
}
