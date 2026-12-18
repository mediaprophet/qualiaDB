#!/usr/bin/env python3
"""
Sync all repositories from:
  - github.com/intenteco           (Biosphere & Earth/Celestial)
  - github.com/qualia-poiesis      (Made-World Artefacts & Civic)
  - github.com/humancentrichealth  (Modular Human Anatomy Atlas)

into docs/data/assets-catalog.json while preserving all existing locally
mirrored assets-stream entries, geometry stats, and SHA-256 digests.
"""

from __future__ import annotations

import json
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

DOCS_ROOT = Path(__file__).resolve().parent.parent
CATALOG_PATH = DOCS_ROOT / "data" / "assets-catalog.json"

SKIP_SLUGS = {
    "devdocs",
    "groundcover-pipeline",
    "game-demo",
    "webizen-os-shell",
    "website",
    "init",
    "healthpod",
    ".github",
}

ORGS = [
    {
        "org": "intenteco",
        "domain": "biosphere",
        "domain_label": "IntentEco · Biosphere (SPC)",
        "licence_policy": "SocialPermissiveCommons",
        "work_packet": "ECO-WP",
    },
    {
        "org": "qualia-poiesis",
        "domain": "made_world",
        "domain_label": "Qualia Poiesis · Made-World (PC)",
        "licence_policy": "PermissiveCommons",
        "work_packet": "POIESIS-WP",
    },
    {
        "org": "humancentrichealth",
        "domain": "human_anatomy",
        "domain_label": "HumanCentricHealth · Anatomy Atlas",
        "licence_policy": "CC-BY-NC-ND-4.0",
        "work_packet": "HCH-ANAT",
    },
]


def gh_list_repos(org: str) -> list[dict[str, Any]]:
    cmd = ["gh", "api", "--paginate", f"orgs/{org}/repos?per_page=100"]
    out = subprocess.check_output(cmd, text=True)
    # --paginate concatenates JSON arrays per page; decode sequentially
    decoder = json.JSONDecoder()
    idx = 0
    repos: list[dict[str, Any]] = []
    n = len(out)
    while idx < n:
        while idx < n and out[idx].isspace():
            idx += 1
        if idx >= n:
            break
        page, end = decoder.raw_decode(out, idx)
        if isinstance(page, list):
            repos.extend(page)
        idx = end
    return repos


def title_from_slug(slug: str) -> str:
    clean = slug
    if clean.startswith("anatomyAtlas-"):
        clean = clean[len("anatomyAtlas-"):]
    return " ".join(w.capitalize() for w in clean.replace("_", "-").split("-") if w)


def classify_anatomy_system(slug: str) -> str:
    s = slug.lower()
    if any(k in s for k in ("skin", "integument", "dermis", "epidermis", "hair", "nail", "breast")):
        return "Integumentary"
    if any(k in s for k in ("cranium", "skull", "clavicle", "rib", "sternum", "vertebra", "spine", "femur", "tibia", "fibula", "humerus", "radius", "ulna", "pelvis", "scapula", "patella", "sacrum", "mandible", "bone", "skeleton", "joint", "cartilage", "hand-bones", "foot-bones")):
        return "Skeletal"
    if any(k in s for k in ("deltoid", "bicep", "tricep", "pectoral", "quadricep", "hamstring", "glute", "abdom", "diaphragm", "muscle", "tendon", "trapezius", "latissimus", "gastrocnemius", "soleus", "sartorius", "masseter", "sternocleidomastoid")):
        return "Muscular"
    if any(k in s for k in ("heart", "aorta", "artery", "vein", "vena-cava", "vascular", "coronary", "carotid", "jugular", "capillary")):
        return "Cardiovascular"
    if any(k in s for k in ("brain", "cerebr", "cerebell", "spinal-cord", "nerve", "vagus", "sciatic", "plexus", "hippocampus", "amygdala", "thalamus", "pituitary", "meninges")):
        return "Nervous"
    if any(k in s for k in ("lung", "trachea", "bronch", "larynx", "pharynx", "alveol", "pleura", "nasal", "sinus")):
        return "Respiratory"
    if any(k in s for k in ("stomach", "liver", "intestin", "colon", "esophagus", "pancreas", "gallbladder", "duodenum", "rectum", "appendix", "salivary", "tongue", "tooth", "teeth")):
        return "Digestive"
    if any(k in s for k in ("kidney", "bladder", "ureter", "urethra", "nephron", "renal")):
        return "Urinary"
    if any(k in s for k in ("thyroid", "adrenal", "pineal", "parathyroid", "thymus", "endocrine")):
        return "Endocrine"
    if any(k in s for k in ("spleen", "lymph", "tonsil", "bone-marrow")):
        return "Lymphatic"
    if any(k in s for k in ("eye", "ear", "cochlea", "retina", "optic")):
        return "Sensory"
    if any(k in s for k in ("uterus", "ovary", "testis", "prostate", "reproductive", "placenta")):
        return "Reproductive"
    return "Anatomy Atlas"


def build_remote_entry(org_meta: dict[str, str], repo: dict[str, Any]) -> dict[str, Any]:
    org = org_meta["org"]
    slug = repo["name"]
    branch = repo.get("default_branch") or "main"
    desc = (repo.get("description") or "").strip()
    title = title_from_slug(slug)
    repo_url = repo.get("html_url") or f"https://github.com/{org}/{slug}"

    ten_d_variants: list[dict[str, Any]] = []
    preview_turnaround: str | None = None
    preview_spectral: str | None = None
    default_stream_url = ""
    default_variant_id = "hero"
    anatomy_system: str | None = None

    if org == "humancentrichealth":
        anatomy_system = classify_anatomy_system(slug)
        category = f"Human Anatomy · {anatomy_system}"
        category_short = f"Anatomy · {anatomy_system}"
        part = slug[len("anatomyAtlas-"):] if slug.startswith("anatomyAtlas-") else slug
        if slug != "anatomyAtlas-master-index":
            rel_10d = f"dist/{part}-hero-v2-emf.10d"
            raw_10d = f"https://raw.githubusercontent.com/{org}/{slug}/{branch}/{rel_10d}"
            cdn_10d = f"https://cdn.jsdelivr.net/gh/{org}/{slug}@{branch}/{rel_10d}"
            ten_d_variants.append({
                "id": "hero",
                "label": f"{title} Hero v2 (.10d)",
                "filename": f"{part}-hero-v2-emf.10d",
                "repo_path": rel_10d,
                "bytes": 0,
                "sha256": "",
                "stream_url": raw_10d,
                "raw_github_url": raw_10d,
                "jsdelivr_url": cdn_10d,
            })
            default_stream_url = raw_10d
            preview_turnaround = f"https://raw.githubusercontent.com/{org}/{slug}/{branch}/previews/{part}_turnaround.png"
            preview_spectral = f"https://raw.githubusercontent.com/{org}/{slug}/{branch}/previews/{part}-emf-slice.png"
    elif org == "intenteco":
        s_low = slug.lower()
        if any(k in s_low for k in ("celestial", "earth", "heliospheric", "terrain", "river", "geomorphic", "magnetosphere", "cotter-")):
            category = "Biosphere · Earth, Terrain & Celestial"
            category_short = "Earth & Celestial"
        else:
            category = "Biosphere · Living Species"
            category_short = "Biosphere · Species"
        default_variant_id = "remote"
    else:
        s_low = slug.lower()
        if any(k in s_low for k in ("car", "truck", "van", "camper", "taxi", "roadster", "vessel", "boat", "bike", "vehicle")):
            category = "Made-World · Vehicles & Mobility"
            category_short = "Vehicles & Mobility"
        elif any(k in s_low for k in ("solar", "battery", "starlink", "inverter", "grid", "turbine", "tower", "bridge", "dome")):
            category = "Made-World · Infrastructure & Energy"
            category_short = "Infrastructure"
        else:
            category = "Made-World · Artefacts & Civic"
            category_short = "Artefacts & Civic"
        default_variant_id = "remote"

    entry: dict[str, Any] = {
        "slug": slug,
        "org": org,
        "domain": org_meta["domain"],
        "domain_label": org_meta["domain_label"],
        "category": category,
        "category_short": category_short,
        "title": title,
        "brief": desc or f"{title} — dedicated Hypermedia asset repository under github.com/{org}/{slug}.",
        "did": f"did:q42:{org}:{slug.replace('-', '_')}",
        "work_packet": org_meta["work_packet"],
        "quality_profile": "production16",
        "licence_policy": org_meta["licence_policy"],
        "epistemic_zone": "reality",
        "embodiment_mode": "holographic_10d_v2",
        "coordinates_10d": [1.0, 2.0, 3.0, -35.2809, 149.13, 580.0, 1732060800.0, 0.95, 0.99, 0.64],
        "dimensions_si": {},
        "animation_clips": [],
        "component_count": 0,
        "strata_count": 7,
        "repository": {
            "org": org,
            "repo_url": repo_url,
            "git_remote": f"{repo_url}.git",
            "default_branch": branch,
            "head_commit": "main",
        },
        "geometry": {
            "vertices": 0,
            "triangles": 0,
            "materials": 0,
            "bbox_diagonal_m": None,
            "bounds_min": None,
            "bounds_max": None,
            "camera_target": [0.0, 0.8, 0.0],
            "camera_distance": 3.0,
        },
        "default_stream_url": default_stream_url,
        "default_variant_id": default_variant_id,
        "ten_d_variants": ten_d_variants,
        "files": [],
        "previews": {
            "turnaround": preview_turnaround,
            "spectral": preview_spectral,
        },
        "remote_index_only": True,
    }
    if anatomy_system:
        entry["anatomy_system"] = anatomy_system
    return entry


def pick_best_preview(paths: list[str]) -> str | None:
    lower_map = [(p, p.lower()) for p in paths]
    priorities = [
        lambda l: l.startswith("previews/") and "turnaround" in l and l.endswith(".png"),
        lambda l: l == "dist/turnaround.png",
        lambda l: l.endswith("turnaround.png"),
        lambda l: l.startswith("previews/") and "three-quarter" in l and l.endswith(".png"),
        lambda l: l.startswith("previews/hero-v2/front-view") and l.endswith(".png"),
        lambda l: l.startswith("previews/front-view") and l.endswith(".png"),
        lambda l: l.endswith("preview_pbr.png"),
        lambda l: l.startswith("previews/") and "emf-slice" not in l and l.endswith(".png"),
        lambda l: l.startswith("previews/") and l.endswith(".png"),
        lambda l: l.endswith("blueprint.svg"),
        lambda l: l.endswith((".png", ".jpg", ".jpeg", ".webp")),
    ]
    for pred in priorities:
        for orig, low in lower_map:
            if pred(low):
                return orig
    return None


def pick_best_spectral(paths: list[str]) -> str | None:
    lower_map = [(p, p.lower()) for p in paths]
    priorities = [
        lambda l: l == "dist/spectral-slice.png",
        lambda l: "emf-slice" in l and l.endswith(".png"),
        lambda l: "spectral" in l and l.endswith(".png"),
    ]
    for pred in priorities:
        for orig, low in lower_map:
            if pred(low):
                return orig
    return None


def hydrate_remote_entry(entry: dict[str, Any]) -> tuple[dict[str, Any], bool, int]:
    org = entry["org"]
    slug = entry["slug"]
    branch = (entry.get("repository") or {}).get("default_branch") or "main"
    try:
        out = subprocess.check_output(
            ["gh", "api", f"repos/{org}/{slug}/git/trees/{branch}?recursive=1"],
            text=True,
            stderr=subprocess.DEVNULL,
        )
        data = json.loads(out)
        tree = [n for n in data.get("tree", []) if n.get("type") == "blob" and isinstance(n.get("path"), str)]
    except Exception:
        return (entry, False, 0)

    paths = [n["path"] for n in tree]
    size_by_path = {n["path"]: int(n.get("size") or 0) for n in tree}

    raw_base = f"https://raw.githubusercontent.com/{org}/{slug}/{branch}"
    cdn_base = f"https://cdn.jsdelivr.net/gh/{org}/{slug}@{branch}"

    preview_path = pick_best_preview(paths)
    spectral_path = pick_best_spectral(paths)

    if preview_path:
        preview_url = f"{raw_base}/{preview_path}"
        entry["preview_image"] = preview_url
        entry.setdefault("previews", {})["turnaround"] = preview_url
    else:
        entry.pop("preview_image", None)
        entry.setdefault("previews", {})["turnaround"] = None

    if spectral_path:
        spectral_url = f"{raw_base}/{spectral_path}"
        entry["spectral_image"] = spectral_url
        entry.setdefault("previews", {})["spectral"] = spectral_url
    else:
        entry.pop("spectral_image", None)
        entry.setdefault("previews", {})["spectral"] = None

    ten_d_paths = [p for p in paths if p.lower().endswith(".10d")]
    # Rank best primary .10d first: pbr / hero-v2-emf / root dist/<slug>.10d / lod0 / others
    def rank_10d(p: str) -> tuple[int, str]:
        l = p.lower()
        if l == f"dist/{slug.lower()}-pbr.10d":
            return (0, p)
        if "hero-v2-emf.10d" in l:
            return (1, p)
        if l == f"dist/{slug.lower()}.10d":
            return (2, p)
        if l.startswith("dist/") and l.endswith("-pbr.10d"):
            return (3, p)
        if l.startswith("dist/") and l.endswith("-emf.10d"):
            return (4, p)
        if l == "dist/lods/lod0.10d":
            return (5, p)
        if l.startswith("dist/") and "/lods/" not in l:
            return (6, p)
        if l.startswith("dist/lods/"):
            return (7, p)
        return (8, p)

    ten_d_paths.sort(key=rank_10d)
    variants: list[dict[str, Any]] = []
    seen_ids: set[str] = set()
    for idx, p in enumerate(ten_d_paths[:8]):
        fname = p.split("/")[-1]
        base_id = "hero" if idx == 0 else fname[:-4].lower().replace(" ", "-")
        vid = base_id
        n = 2
        while vid in seen_ids:
            vid = f"{base_id}-{n}"
            n += 1
        seen_ids.add(vid)
        raw_url = f"{raw_base}/{p}"
        cdn_url = f"{cdn_base}/{p}"
        variants.append({
            "id": vid,
            "label": fname,
            "filename": fname,
            "repo_path": p,
            "bytes": size_by_path.get(p, 0),
            "sha256": "",
            "stream_url": raw_url,
            "raw_github_url": raw_url,
            "jsdelivr_url": cdn_url,
        })

    if variants:
        entry["ten_d_variants"] = variants
        entry["default_variant_id"] = variants[0]["id"]
        entry["default_stream_url"] = variants[0]["stream_url"]

    hmc_paths = sorted([p for p in paths if p.lower().endswith(".hmc")])
    if hmc_paths:
        hp = hmc_paths[0]
        entry["hmc_container"] = {
            "filename": hp.split("/")[-1],
            "repo_path": hp,
            "bytes": size_by_path.get(hp, 0),
            "sha256": "",
            "raw_github_url": f"{raw_base}/{hp}",
        }

    return (entry, bool(preview_path), len(variants))


def main() -> int:
    import concurrent.futures

    existing = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))
    existing_by_key: dict[tuple[str, str], dict[str, Any]] = {}
    for asset in existing.get("assets", []):
        existing_by_key[(asset["org"], asset["slug"])] = asset

    merged: list[dict[str, Any]] = []
    org_counts: dict[str, int] = {}

    for org_meta in ORGS:
        org = org_meta["org"]
        print(f"Fetching repos for github.com/{org}...", file=sys.stderr)
        repos = gh_list_repos(org)
        count = 0
        for repo in sorted(repos, key=lambda r: r["name"].lower()):
            slug = repo["name"]
            if slug in SKIP_SLUGS or repo.get("archived"):
                continue
            key = (org, slug)
            if key in existing_by_key and not existing_by_key[key].get("remote_index_only"):
                merged.append(existing_by_key[key])
            else:
                merged.append(build_remote_entry(org_meta, repo))
            count += 1
        org_counts[org] = count
        print(f"  -> {org}: {count} indexed asset repos", file=sys.stderr)

    to_hydrate = [i for i, a in enumerate(merged) if a.get("remote_index_only")]
    print(f"Hydrating real previews & .10d trees for {len(to_hydrate)} remote repos...", file=sys.stderr)
    with_preview = 0
    without_preview: list[str] = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=16) as ex:
        futures = {ex.submit(hydrate_remote_entry, merged[i]): i for i in to_hydrate}
        done_n = 0
        for fut in concurrent.futures.as_completed(futures):
            idx = futures[fut]
            entry, has_prev, _ = fut.result()
            merged[idx] = entry
            if has_prev:
                with_preview += 1
            else:
                without_preview.append(f"{entry['org']}/{entry['slug']}")
            done_n += 1
            if done_n % 100 == 0 or done_n == len(to_hydrate):
                print(f"  hydrated {done_n}/{len(to_hydrate)} (previews found: {with_preview})", file=sys.stderr)

    if without_preview:
        print(f"Repos with no preview image ({len(without_preview)}): {without_preview[:25]}", file=sys.stderr)

    existing["generated_at_utc"] = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    existing["summary"] = existing.get("summary", {})
    existing["summary"]["total_assets"] = len(merged)
    existing["summary"]["total_repositories"] = len(merged)
    existing["summary"]["intenteco_biosphere_count"] = org_counts.get("intenteco", 0)
    existing["summary"]["intenteco_repositories"] = org_counts.get("intenteco", 0)
    existing["summary"]["qualia_poiesis_made_world_count"] = org_counts.get("qualia-poiesis", 0)
    existing["summary"]["poiesis_repositories"] = org_counts.get("qualia-poiesis", 0)
    existing["summary"]["humancentrichealth_anatomy_count"] = org_counts.get("humancentrichealth", 0)
    existing["summary"]["humancentrichealth_repositories"] = org_counts.get("humancentrichealth", 0)
    existing["summary"]["organizations"] = [
        "https://github.com/intenteco",
        "https://github.com/qualia-poiesis",
        "https://github.com/humancentrichealth",
    ]
    existing["assets"] = merged

    CATALOG_PATH.write_text(json.dumps(existing, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"Wrote {len(merged)} total repositories to {CATALOG_PATH}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
