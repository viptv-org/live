#!/usr/bin/env python3
"""Build compact gzipped offline geo, broadcast station, and category assets for live-regions.

Sources (all public-domain, CC0, or CC-BY-4.0):
- US Census Bureau 2025 ZCTA Gazetteer (public domain)
- GeoNames US.zip and CA.zip postal codes (CC-BY-4.0)
- FCC LMS facility/application tables & TV_service_contour_current.zip (public domain)
- ISED Canada Broadcasting Database baserad.zip tvstatio.dbf (Open Government Licence - Canada)
- iptv-org/database channels.json (CC0)

Usage:
  python3 scripts/build-region-data.py --inputs <dir-with-raw-downloads> [--out crates/live-regions/data]
"""
from __future__ import annotations

import argparse
import gzip
import json
import os
import re
import struct
import unicodedata
import zipfile
from collections import defaultdict
from pathlib import Path

CA_PROVINCES = {"AB", "BC", "MB", "NB", "NL", "NS", "NT", "NU", "ON", "PE", "QC", "SK", "YT"}
SV_RANK = {"DTV": 4, "DTS": 4, "DCA": 3, "LPD": 2}

CATEGORY_MAP = {
    "news": "N",
    "business": "N",
    "weather": "N",
    "legislative": "N",
    "sports": "S",
    "outdoor": "S",
    "movies": "M",
    "classic": "M",
    "entertainment": "E",
    "series": "E",
    "comedy": "E",
    "lifestyle": "E",
    "cooking": "E",
    "culture": "E",
    "auto": "E",
    "kids": "K",
    "animation": "K",
    "family": "K",
    "documentary": "D",
    "science": "D",
    "education": "D",
    "travel": "D",
    "music": "U",
    "religious": "G",
    "shop": "G",
    "general": "G",
}

NOISE_WORDS = {
    "hd", "fhd", "uhd", "sd", "hq", "4k", "8k", "hevc", "tv", "channel", "east", "west",
    "pacific", "plus", "live", "raw", "vip", "backup",
}


def norm_key(name: str) -> str:
    folded = "".join(
        c for c in unicodedata.normalize("NFKD", name) if not unicodedata.combining(c)
    ).lower()
    folded = re.sub(r"\([^)]*\)|\[[^\]]*\]|\{[^}]*\}", " ", folded)
    folded = folded.replace("+", " plus ").replace("&", " and ")
    words = [w for w in re.split(r"[^a-z0-9]+", folded) if w and w not in NOISE_WORDS]
    return "".join(words)


def write_gz(path: Path, payload: bytes) -> int:
    compressed = gzip.compress(payload, compresslevel=9, mtime=0)
    path.write_bytes(compressed)
    return len(compressed)


def build_us_zips(inputs: Path, out: Path) -> int:
    zips: dict[str, tuple[str, str, float, float]] = {}
    gn_path = inputs / "geonames" / "US.txt"
    if gn_path.exists():
        with gn_path.open(encoding="utf-8", errors="replace") as f:
            for line in f:
                p = line.rstrip("\n").split("\t")
                if len(p) < 11:
                    continue
                code = p[1].strip()
                if not re.fullmatch(r"\d{5}", code):
                    continue
                city = p[2].strip().replace("\t", " ")
                state = p[4].strip().upper()
                try:
                    lat, lon = float(p[9]), float(p[10])
                except ValueError:
                    continue
                if code not in zips:
                    zips[code] = (city, state, lat, lon)

    gaz_path = inputs / "2025_Gaz_zcta_national.txt"
    if gaz_path.exists():
        with gaz_path.open(encoding="utf-8", errors="replace") as f:
            f.readline()
            for line in f:
                p = line.strip().split("|")
                if len(p) < 8:
                    continue
                code = p[0].strip()
                if not re.fullmatch(r"\d{5}", code):
                    continue
                try:
                    lat, lon = float(p[6]), float(p[7])
                except ValueError:
                    continue
                if code in zips:
                    city, state, _, _ = zips[code]
                    zips[code] = (city, state, lat, lon)
                else:
                    zips[code] = ("", "", lat, lon)

    rows = [
        f"{code}\t{city}\t{state}\t{lat:.4f}\t{lon:.4f}"
        for code, (city, state, lat, lon) in sorted(zips.items())
    ]
    gz_len = write_gz(out / "us_zips.tsv.gz", ("\n".join(rows) + "\n").encode("utf-8"))
    print(f"us_zips.tsv.gz: {len(rows):,} ZIPs -> {gz_len / 1024:.1f} KB")
    return len(rows)


def build_us_stations_and_contours(inputs: Path, out: Path) -> tuple[int, int]:
    fcc_all = json.loads((inputs / "fcc_tv_parsed.json").read_text(encoding="utf-8"))
    by_base: dict[str, dict] = {}
    fac_by_id: dict[str, dict] = {}
    app_to_fac: dict[str, dict] = {}

    for rec in fcc_all:
        fac_by_id[rec["facility_id"]] = rec
        if rec.get("license_filing_id"):
            app_to_fac[rec["license_filing_id"]] = rec
        bc = rec["base_call"]
        sv = rec["service"]
        if sv not in SV_RANK or not re.fullmatch(r"[KW][A-Z]{2,3}", bc):
            continue
        if "lat" not in rec or "lon" not in rec:
            continue
        prev = by_base.get(bc)
        rank = (SV_RANK[sv], bool(rec.get("virtual_channel")), bool(rec.get("network_affiliation")))
        prev_rank = (
            (SV_RANK[prev["service"]], bool(prev.get("virtual_channel")), bool(prev.get("network_affiliation")))
            if prev
            else (-1, False, False)
        )
        if rank > prev_rank:
            by_base[bc] = rec

    stations = []
    for bc, rec in sorted(by_base.items()):
        stations.append({
            "c": bc,
            "f": rec["callsign"],
            "s": rec["service"],
            "v": rec.get("virtual_channel", ""),
            "n": rec.get("network_affiliation", ""),
            "d": rec.get("nielsen_dma_rank", ""),
            "ci": rec.get("city", ""),
            "st": rec.get("state", ""),
            "la": round(float(rec["lat"]), 4),
            "lo": round(float(rec["lon"]), 4),
        })
    st_len = write_gz(
        out / "us_stations.json.gz",
        json.dumps(stations, separators=(",", ":")).encode("utf-8"),
    )
    print(f"us_stations.json.gz: {len(stations):,} stations -> {st_len / 1024:.1f} KB")

    app_fac_path = inputs / "fcc_tvstudy" / "application_facility.dat"
    if app_fac_path.exists():
        with app_fac_path.open(encoding="utf-8", errors="replace") as f:
            cols = f.readline().strip().split("|")
            ix = {c: i for i, c in enumerate(cols)}
            for line in f:
                p = line.rstrip("\n").split("|")
                if len(p) <= max(ix["afac_facility_id"], ix["afac_application_id"]):
                    continue
                fid = p[ix["afac_facility_id"]].strip()
                aid = p[ix["afac_application_id"]].strip()
                if fid in fac_by_id and aid not in app_to_fac:
                    app_to_fac[aid] = fac_by_id[fid]

    cdir = inputs / "fcc_contours"
    cfiles = sorted(cdir.glob("*.txt")) if cdir.exists() else []
    contours_by_call: dict[str, tuple[int, list[list[int]]]] = {}
    if cfiles:
        with cfiles[0].open(encoding="utf-8", errors="replace") as f:
            f.readline()
            for line in f:
                p = line.rstrip("\n").split("|")
                if len(p) < 365:
                    continue
                fac = app_to_fac.get(p[2].strip())
                if not fac:
                    continue
                bc = fac["base_call"]
                sv = fac["service"]
                if bc not in by_base or sv not in ("DTV", "DTS", "DCA"):
                    continue
                try:
                    pts = []
                    for a in range(0, 360, 10):
                        lat_s, lon_s = p[5 + a].split(",")
                        pts.append([int(round(float(lat_s.strip()) * 1000)), int(round(float(lon_s.strip()) * 1000))])
                except ValueError:
                    continue
                rank = SV_RANK.get(sv, 0)
                prev = contours_by_call.get(bc)
                if prev is None or rank >= prev[0]:
                    contours_by_call[bc] = (rank, pts)

    contour_list = [[bc, pts] for bc, (_, pts) in sorted(contours_by_call.items())]
    c_len = write_gz(
        out / "us_contours.json.gz",
        json.dumps(contour_list, separators=(",", ":")).encode("utf-8"),
    )
    print(f"us_contours.json.gz: {len(contour_list):,} contours -> {c_len / 1024:.1f} KB")
    return len(stations), len(contour_list)


def dms_to_deg(raw: str, negate: bool = False) -> float | None:
    s = raw.strip()
    if not s or not s.isdigit() or len(s) < 5:
        return None
    sec = int(s[-2:])
    mins = int(s[-4:-2])
    deg = int(s[:-4])
    val = deg + mins / 60.0 + sec / 3600.0
    return -val if negate else val


def build_canada(inputs: Path, out: Path) -> tuple[int, int]:
    fsas: dict[str, tuple[str, str, float, float]] = {}
    ca_txt = inputs / "geonames" / "CA.txt"
    if ca_txt.exists():
        with ca_txt.open(encoding="utf-8", errors="replace") as f:
            for line in f:
                p = line.rstrip("\n").split("\t")
                if len(p) < 11:
                    continue
                fsa = p[1].strip().upper()
                if not re.fullmatch(r"[A-Z]\d[A-Z]", fsa):
                    continue
                city = p[2].strip().split("(")[0].strip().replace("\t", " ")
                prov = p[4].strip().upper()
                try:
                    lat, lon = float(p[9]), float(p[10])
                except ValueError:
                    continue
                if fsa not in fsas:
                    fsas[fsa] = (city, prov, lat, lon)

    fsa_rows = [
        f"{fsa}\t{city}\t{prov}\t{lat:.4f}\t{lon:.4f}"
        for fsa, (city, prov, lat, lon) in sorted(fsas.items())
    ]
    fsa_len = write_gz(out / "ca_fsas.tsv.gz", ("\n".join(fsa_rows) + "\n").encode("utf-8"))
    print(f"ca_fsas.tsv.gz: {len(fsa_rows):,} FSAs -> {fsa_len / 1024:.1f} KB")

    stations_by_key: dict[tuple[str, str, str], dict] = {}
    baserad = inputs / "baserad.zip"
    if baserad.exists():
        with zipfile.ZipFile(baserad) as zf:
            data = zf.read("tvstatio.dbf")
        num_rec, hdr_len, rec_len = struct.unpack("<IHH", data[4:12])
        fields = []
        pos = 32
        while data[pos] != 0x0D:
            fields.append((data[pos:pos + 11].split(b"\x00")[0].decode("ascii"), data[pos + 16]))
            pos += 32
        for i in range(num_rec):
            off = hdr_len + i * rec_len
            if data[off] == 0x2A:
                continue
            p = off + 1
            row = {}
            for fn, fl in fields:
                row[fn] = data[p:p + fl].decode("latin1", "replace").strip()
                p += fl
            prov = row.get("PROVINCE", "").upper()
            if prov not in CA_PROVINCES:
                continue
            if row.get("BANNER", "") not in ("OP", "AU"):
                continue
            cs = row.get("CALL_SIGN", "").upper()
            m = re.match(r"^(C[A-Z]{3})(?:-[A-Z0-9]+)?$", cs)
            if not m:
                continue
            lat = dms_to_deg(row.get("LATITUDE", ""), negate=False)
            lon = dms_to_deg(row.get("LONGITUDE", ""), negate=True)
            if lat is None or lon is None:
                continue
            bc = m.group(1)
            city = row.get("CITY", "")
            key = (bc, prov, city.lower())
            is_primary = cs == f"{bc}-DT" or cs == bc
            prev = stations_by_key.get(key)
            if prev is None or is_primary:
                stations_by_key[key] = {
                    "c": bc,
                    "f": cs,
                    "v": row.get("CHANNEL", ""),
                    "n": row.get("NETWORK", ""),
                    "ci": city,
                    "st": prov,
                    "la": round(lat, 4),
                    "lo": round(lon, 4),
                }

    ca_stations = sorted(stations_by_key.values(), key=lambda r: (r["c"], r["st"], r["ci"]))
    ca_st_len = write_gz(
        out / "ca_stations.json.gz",
        json.dumps(ca_stations, separators=(",", ":")).encode("utf-8"),
    )
    print(f"ca_stations.json.gz: {len(ca_stations):,} transmitters -> {ca_st_len / 1024:.1f} KB")
    return len(fsa_rows), len(ca_stations)


def build_global_categories(inputs: Path, out: Path) -> int:
    channels = json.loads((inputs / "iptv_org_channels.json").read_text(encoding="utf-8"))
    # Map (cc, norm_key) -> single-char category code; skip xxx/adult entries.
    votes: dict[tuple[str, str], dict[str, int]] = defaultdict(lambda: defaultdict(int))
    for ch in channels:
        cats = [c.lower() for c in (ch.get("categories") or [])]
        if "xxx" in cats or ch.get("is_nsfw"):
            continue
        cc = (ch.get("country") or "").strip().lower()
        if cc == "gb":
            cc = "uk"
        if len(cc) != 2:
            continue
        mapped = None
        for cat in cats:
            if cat in CATEGORY_MAP and CATEGORY_MAP[cat] != "G":
                mapped = CATEGORY_MAP[cat]
                break
        if mapped is None:
            continue
        names = [ch.get("name") or ""] + list(ch.get("alt_names") or [])
        for raw in names:
            k = norm_key(raw)
            if len(k) < 3 or len(k) > 40:
                continue
            votes[(cc, k)][mapped] += 1

    rows = []
    for (cc, k), counts in sorted(votes.items()):
        best = max(counts.items(), key=lambda item: (item[1], item[0]))[0]
        rows.append(f"{cc}\t{k}\t{best}")

    gz_len = write_gz(out / "global_categories.tsv.gz", ("\n".join(rows) + "\n").encode("utf-8"))
    print(f"global_categories.tsv.gz: {len(rows):,} entries -> {gz_len / 1024:.1f} KB")
    return len(rows)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--inputs", type=Path, required=True)
    parser.add_argument("--out", type=Path, default=Path("crates/live-regions/data"))
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    build_us_zips(args.inputs, args.out)
    build_us_stations_and_contours(args.inputs, args.out)
    build_canada(args.inputs, args.out)
    build_global_categories(args.inputs, args.out)
    total = sum(p.stat().st_size for p in args.out.glob("*.gz"))
    print(f"TOTAL compressed assets in {args.out}: {total / 1024:.1f} KB ({total / (1024 * 1024):.2f} MB)")


if __name__ == "__main__":
    main()
