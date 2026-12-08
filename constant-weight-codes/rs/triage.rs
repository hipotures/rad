//! Live Brouwer CWC table triage (`cwc triage`) and submission package builder
//! (`cwc prepare-submission`) in 100% pure zero-dependency Rust.
//!
//! Fetches `https://aeb.win.tue.nl/codes/Andw.html` via `curl -fsSL` (with `--html` offline
//! override), parses open cells with `n <= 32` and `d in {8, 10, 12, 14}`, scores expected
//! value for our RTX 4090 Mode A/B + Orbit engine, and writes `work/triage/targets.json`.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::code::{
    AffineHullF2, CwcParams, analyze_structure, load_seed, save_canonical_hex, verify_code,
};
use crate::telemetry::{
    comb_u64, fmt_commas, json_escape, sha256_hex, source_tree_sha256, utc_now_iso_and_epoch,
};

pub const BROUWER_URL: &str = "https://aeb.win.tue.nl/codes/Andw.html";
pub const BROUWER_BASE_URL: &str = "https://aeb.win.tue.nl/codes/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrouwerCell {
    pub n: u32,
    pub d: u32,
    pub w: u32,
    pub lb: u64,
    pub ub: u64,
    pub href: Option<String>,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct TriageTarget {
    pub cell: BrouwerCell,
    pub gap: u64,
    pub rel_gap: f64,
    pub odd_parity_anomaly: bool,
    pub prev_w_lb: Option<u64>,
    pub space: u64,
    pub est_sweep_ms: f64,
    pub fits_48k_smem: bool,
    pub neighbors_with_seeds: Vec<String>,
    pub ev_score: f64,
    pub recommended_track: &'static str,
}

/// Fetch live `Andw.html` via `curl -fsSL` (caching to `cache_path`), or read `html_override`.
pub fn fetch_or_load_html(
    cache_path: &Path,
    html_override: Option<&Path>,
) -> Result<String, String> {
    if let Some(p) = html_override {
        return fs::read_to_string(p)
            .map_err(|e| format!("reading offline html {}: {e}", p.display()));
    }
    if let Some(parent) = cache_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("creating cache dir {}: {e}", parent.display()))?;
    }
    let tmp_path = cache_path.with_extension("html.tmp");
    let status = Command::new("curl")
        .args(["-fsSL", "--max-time", "20", BROUWER_URL, "-o"])
        .arg(&tmp_path)
        .status();
    match status {
        Ok(st) if st.success() => {
            fs::rename(&tmp_path, cache_path)
                .map_err(|e| format!("renaming {}: {e}", cache_path.display()))?;
            fs::read_to_string(cache_path)
                .map_err(|e| format!("reading {}: {e}", cache_path.display()))
        }
        Ok(st) => {
            let _ = fs::remove_file(&tmp_path);
            if cache_path.is_file() {
                eprintln!(
                    "WARNING: curl exited with {st}; falling back to cached {}",
                    cache_path.display()
                );
                fs::read_to_string(cache_path)
                    .map_err(|e| format!("reading cached {}: {e}", cache_path.display()))
            } else {
                Err(format!("curl failed ({st}) fetching {BROUWER_URL} and no cache found"))
            }
        }
        Err(e) => {
            let _ = fs::remove_file(&tmp_path);
            if cache_path.is_file() {
                eprintln!(
                    "WARNING: failed to spawn curl ({e}); falling back to cached {}",
                    cache_path.display()
                );
                fs::read_to_string(cache_path)
                    .map_err(|er| format!("reading cached {}: {er}", cache_path.display()))
            } else {
                Err(format!("spawning curl failed: {e}"))
            }
        }
    }
}

/// Extract the first `href="..."` inside an HTML fragment.
fn extract_href(frag: &str) -> Option<String> {
    let lower = frag.to_ascii_lowercase();
    let idx = lower.find("href=")?;
    let rest = &frag[idx + 5..];
    let quote = rest.as_bytes().first().copied()?;
    if quote == b'"' || quote == b'\'' {
        let inner = &rest[1..];
        let end = inner.find(quote as char)?;
        Some(inner[..end].to_string())
    } else {
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

/// Extract text inside the first `<sup>...</sup>` tag (for construction note like `g`, `c`, `Sta`).
fn extract_first_sup(frag: &str) -> String {
    let lower = frag.to_ascii_lowercase();
    let Some(s) = lower.find("<sup") else {
        return String::new();
    };
    let Some(gt) = lower[s..].find('>') else {
        return String::new();
    };
    let start = s + gt + 1;
    let Some(end_rel) = lower[start..].find("</sup>") else {
        return String::new();
    };
    strip_tags(&frag[start..start + end_rel]).trim().to_string()
}

/// Remove all `<sup>...</sup>` blocks (citations/labels), then strip all HTML tags.
fn strip_sup_and_tags(frag: &str) -> String {
    let mut no_sup = String::with_capacity(frag.len());
    let mut rest = frag;
    loop {
        let lower = rest.to_ascii_lowercase();
        let Some(pos) = lower.find("<sup") else {
            no_sup.push_str(rest);
            break;
        };
        no_sup.push_str(&rest[..pos]);
        if let Some(close) = lower[pos..].find("</sup>") {
            rest = &rest[pos + close + 6..];
        } else {
            break;
        }
    }
    strip_tags(&no_sup)
}

fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// Parse a Brouwer cell text (after removing `<sup>...</sup>` and tags) into `(lb, ub)`.
fn parse_bound_text(raw: &str) -> Option<(u64, u64)> {
    let cleaned = raw
        .replace("&nbsp;", " ")
        .replace("&ndash;", "-")
        .replace('\u{2013}', "-")
        .replace('\u{2014}', "-")
        .replace('.', "")
        .replace(',', "");
    let s = cleaned.trim();
    if s.is_empty() {
        return None;
    }
    if let Some((a, b)) = s.split_once('-') {
        let lb: u64 = a.trim().parse().ok()?;
        let ub: u64 = b.trim().parse().ok()?;
        if ub >= lb {
            return Some((lb, ub));
        }
        return None;
    }
    let v: u64 = s.parse().ok()?;
    Some((v, v))
}

/// Split an HTML block into `<tr>...</tr>` slices.
fn extract_elements<'a>(html: &'a str, tag: &str) -> Vec<&'a str> {
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = lower[pos..].find(&open_pat) {
        let start = pos + rel;
        let after = start + open_pat.len();
        // Ensure tag boundary (space, '>', '/', '\n', '\r', '\t')
        if let Some(ch) = lower[after..].chars().next()
            && !matches!(ch, '>' | ' ' | '\t' | '\n' | '\r' | '/')
        {
            pos = after;
            continue;
        }
        let Some(gt_rel) = lower[start..].find('>') else {
            break;
        };
        let content_start = start + gt_rel + 1;
        // Find matching closing tag or next same-tag open (Brouwer HTML sometimes omits </td>)
        let close_opt = lower[content_start..].find(&close_pat);
        if let Some(c_rel) = close_opt {
            out.push(&html[content_start..content_start + c_rel]);
            pos = content_start + c_rel + close_pat.len();
        } else {
            break;
        }
    }
    out
}

/// Parse all cells from Brouwer's `Andw.html` for `d in {8, 10, 12, 14}` and `n <= 32`.
pub fn parse_brouwer_tables(html: &str) -> Vec<BrouwerCell> {
    let mut cells: BTreeMap<(u32, u32, u32), BrouwerCell> = BTreeMap::new();
    let lower = html.to_ascii_lowercase();

    for &d in &[8u32, 10, 12, 14] {
        let anchor = format!("<a name=\"d{d}\"");
        let Some(sec_start) = lower.find(&anchor) else {
            continue;
        };
        let next_anchor = format!("<a name=\"d{}\"", d + 2);
        let sec_end = lower[sec_start + anchor.len()..]
            .find(&next_anchor)
            .map(|r| sec_start + anchor.len() + r)
            .unwrap_or(html.len());
        let section = &html[sec_start..sec_end];

        // 1. Primary n\w matrix table right after the section heading.
        if let Some(tbl_start) = section.to_ascii_lowercase().find("<table")
            && let Some(tbl_end_rel) = section[tbl_start..].to_ascii_lowercase().find("</table>")
        {
            let tbl = &section[tbl_start..tbl_start + tbl_end_rel + 8];
            let rows = extract_elements(tbl, "tr");
            let mut weights: Vec<u32> = Vec::new();
            for row in rows {
                let ths = extract_elements(row, "th");
                let tds = extract_elements(row, "td");
                if tds.is_empty() && ths.len() >= 2 {
                    // Header row: <th>n\w</th> <th>7</th> <th>8</th> ...
                    if weights.is_empty() {
                        for th in &ths[1..] {
                            if let Ok(w) = strip_tags(th).trim().parse::<u32>() {
                                weights.push(w);
                            }
                        }
                    }
                    continue;
                }
                if ths.len() != 1 || weights.is_empty() {
                    continue;
                }
                let Ok(n) = strip_tags(ths[0]).trim().parse::<u32>() else {
                    continue;
                };
                if n > 32 {
                    continue;
                }
                for (col_idx, td) in tds.iter().enumerate() {
                    let Some(&w) = weights.get(col_idx) else {
                        break;
                    };
                    let txt = strip_sup_and_tags(td);
                    let Some((lb, ub)) = parse_bound_text(&txt) else {
                        continue;
                    };
                    let href = extract_href(td);
                    let note = extract_first_sup(td);
                    cells.insert(
                        (n, d, w),
                        BrouwerCell {
                            n,
                            d,
                            w,
                            lb,
                            ub,
                            href,
                            note,
                        },
                    );
                }
            }
        }

        // 2. Also scan horizontal `Values of A(n,d,w)` / `Lower bounds for A(n,8,8)` sub-tables
        //    so cells like A(29..32, 8, 5..8) are included too.
        let sec_lower = section.to_ascii_lowercase();
        let mut hpos = 0usize;
        while let Some(h3_rel) = sec_lower[hpos..].find("<h3") {
            let h3_start = hpos + h3_rel;
            let Some(h3_end_rel) = sec_lower[h3_start..].find("</h3>") else {
                break;
            };
            let heading = strip_tags(&section[h3_start..h3_start + h3_end_rel]);
            hpos = h3_start + h3_end_rel + 5;

            let needle = format!("A(n,{d},");
            let Some(a_idx) = heading.find(&needle) else {
                continue;
            };
            let after = &heading[a_idx + needle.len()..];
            let Some(rparen) = after.find(')') else {
                continue;
            };
            let Ok(w) = after[..rparen].trim().parse::<u32>() else {
                continue;
            };

            // Find the next table before the next <h3>
            let next_h3 = sec_lower[hpos..].find("<h3").map(|r| hpos + r).unwrap_or(section.len());
            let sub = &section[hpos..next_h3];
            if let Some(ts) = sub.to_ascii_lowercase().find("<table")
                && let Some(te) = sub[ts..].to_ascii_lowercase().find("</table>")
            {
                let tbl = &sub[ts..ts + te + 8];
                let rows = extract_elements(tbl, "tr");
                let mut i = 0usize;
                while i + 1 < rows.len() {
                    let r_n = extract_elements(rows[i], "td");
                    let r_v = extract_elements(rows[i + 1], "td");
                    if !r_n.is_empty()
                        && r_n.len() == r_v.len()
                        && r_n
                            .iter()
                            .all(|x| strip_tags(x).trim().parse::<u32>().is_ok())
                    {
                        for (cn, cv) in r_n.iter().zip(r_v.iter()) {
                            let n: u32 = strip_tags(cn).trim().parse().unwrap();
                            if n <= 32 {
                                let txt = strip_sup_and_tags(cv);
                                if let Some((lb, ub)) = parse_bound_text(&txt) {
                                    cells.entry((n, d, w)).or_insert(BrouwerCell {
                                        n,
                                        d,
                                        w,
                                        lb,
                                        ub,
                                        href: extract_href(cv),
                                        note: extract_first_sup(cv),
                                    });
                                }
                            }
                        }
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
            }
        }
    }

    cells.into_values().collect()
}

/// Calibrated RTX 4090 Mode A full-space sweep time estimate in milliseconds.
/// Empirically calibrated to Phase-2.5 benchmarks:
///   A(28,12,13) space=37.4M  -> ~0.47 ms
///   A(31,14,15) space=300.5M -> ~3.44 ms
///   A(32,12,13) space=347.4M -> ~4.64 ms
///   A(32,12,15) space=565.7M -> ~7.63 ms
pub fn estimate_sweep_ms(space: u64, m: u64) -> f64 {
    let base_ms = (space as f64) / 76_000_000.0;
    let m_factor = (0.75 + 0.25 * (m as f64 / 500.0)).clamp(0.7, 2.5);
    (base_ms * m_factor).max(0.02)
}

/// Look up canonical cell `(n, d, w)` using complement symmetry `A(n,d,w) = A(n,d,n-w)`.
fn lookup_cell<'a>(
    map: &'a HashMap<(u32, u32, u32), &'a BrouwerCell>,
    n: u32,
    d: u32,
    w: u32,
) -> Option<&'a BrouwerCell> {
    if w == 0 || w >= n {
        return None;
    }
    let w_canon = w.min(n - w);
    map.get(&(n, d, w_canon)).copied()
}

/// Score and rank all open cells (`lb < ub`, `16 <= n <= 32`, `d in {8, 10, 12, 14}`).
pub fn score_open_targets(all_cells: &[BrouwerCell]) -> Vec<TriageTarget> {
    let map: HashMap<(u32, u32, u32), &BrouwerCell> =
        all_cells.iter().map(|c| ((c.n, c.d, c.w), c)).collect();

    let mut targets = Vec::new();
    for cell in all_cells {
        if cell.n < 16 || cell.n > 32 || cell.lb >= cell.ub {
            continue;
        }
        let gap = cell.ub - cell.lb;
        let rel_gap = if cell.lb > 0 {
            (gap as f64) / (cell.lb as f64)
        } else {
            0.0
        };

        let prev_w_lb = if cell.w > 1 {
            lookup_cell(&map, cell.n, cell.d, cell.w - 1).map(|c| c.lb)
        } else {
            None
        };
        let odd_parity_anomaly =
            (cell.w % 2 == 1) && prev_w_lb.is_some_and(|prev| cell.lb < prev);

        let space = comb_u64(cell.n, cell.w);
        let m_target = cell.lb + 1;
        let est_sweep_ms = estimate_sweep_ms(space, m_target);
        let fits_48k_smem = m_target <= 2500;

        let mut neighbors_with_seeds = Vec::new();
        let nb_specs = [
            (cell.n.saturating_sub(1), cell.d, cell.w, "n-1,w"),
            (cell.n + 1, cell.d, cell.w, "n+1,w"),
            (cell.n + 1, cell.d, cell.w + 1, "n+1,w+1"),
        ];
        for (nn, nd, nw, tag) in nb_specs {
            if let Some(nc) = lookup_cell(&map, nn, nd, nw)
                && let Some(ref href) = nc.href
            {
                neighbors_with_seeds.push(format!("{tag}:A({nn},{nd},{nw})>={} [{href}]", nc.lb));
            }
        }

        // Transparent expected-value score tailored to our RTX 4090 Mode A/B + Orbit engine.
        let mut ev = 0.0;
        if odd_parity_anomaly {
            ev += 35.0;
        }
        ev += 22.0 * rel_gap.min(2.5);
        ev += 4.0 * (gap as f64).ln_1p();
        if fits_48k_smem {
            ev += 15.0;
            if (40..=1200).contains(&m_target) {
                ev += 12.0;
            } else if m_target <= 2500 {
                ev += 5.0;
            } else {
                ev += 2.0;
            }
        } else {
            ev -= 40.0;
        }
        if est_sweep_ms <= 5.0 {
            ev += 10.0;
        } else if est_sweep_ms <= 10.0 {
            ev += 6.0;
        } else {
            ev += 1.0;
        }
        ev += 4.0 * (neighbors_with_seeds.len() as f64);
        if cell.href.is_some() {
            ev += 3.0;
        }
        if cell.note == "g" || cell.note == "c" {
            ev += 5.0;
        }

        let recommended_track = if !fits_48k_smem {
            "Track B (Orbit) / Out-of-SMEM"
        } else if odd_parity_anomaly {
            "Track A (Neighbor+PT Mode B) + Track B (Orbit)"
        } else if cell.note == "g" || cell.note == "c" {
            "Track A (PT Mode B + Adaptive D&R)"
        } else if m_target <= 300 {
            "Track B (Orbit -> GPU Polish) + Track A"
        } else {
            "Track A (Neighbor+PT Mode B)"
        };

        targets.push(TriageTarget {
            cell: cell.clone(),
            gap,
            rel_gap,
            odd_parity_anomaly,
            prev_w_lb,
            space,
            est_sweep_ms,
            fits_48k_smem,
            neighbors_with_seeds,
            ev_score: ev,
            recommended_track,
        });
    }

    targets.sort_by(|a, b| {
        b.ev_score
            .partial_cmp(&a.ev_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.gap.cmp(&a.gap))
            .then_with(|| a.cell.n.cmp(&b.cell.n))
    });
    targets
}

pub fn targets_to_json(targets: &[TriageTarget], source_desc: &str) -> String {
    let (ts, epoch) = utc_now_iso_and_epoch();
    let mut out = String::with_capacity(targets.len() * 320 + 256);
    out.push_str("{\n");
    out.push_str(&format!("  \"generated_utc\": \"{ts}\",\n"));
    out.push_str(&format!("  \"generated_epoch\": {epoch},\n"));
    out.push_str(&format!("  \"source\": \"{}\",\n", json_escape(source_desc)));
    out.push_str(&format!(
        "  \"source_tree_sha256\": \"{}\",\n",
        source_tree_sha256()
    ));
    out.push_str(&format!("  \"open_cells_count\": {},\n", targets.len()));
    out.push_str("  \"targets\": [\n");
    for (idx, t) in targets.iter().enumerate() {
        let c = &t.cell;
        let href_json = match &c.href {
            Some(h) => format!("\"{}{}\"", BROUWER_BASE_URL, json_escape(h)),
            None => "null".to_string(),
        };
        let prev_json = match t.prev_w_lb {
            Some(v) => v.to_string(),
            None => "null".to_string(),
        };
        let mut nbs = String::from("[");
        for (j, nb) in t.neighbors_with_seeds.iter().enumerate() {
            if j > 0 {
                nbs.push(',');
            }
            nbs.push('"');
            nbs.push_str(&json_escape(nb));
            nbs.push('"');
        }
        nbs.push(']');
        out.push_str(&format!(
            concat!(
                "    {{\"rank\":{},\"n\":{},\"d\":{},\"w\":{},\"lb\":{},\"ub\":{},\"gap\":{},\"rel_gap\":{:.4},",
                "\"odd_parity_anomaly\":{},\"prev_w_lb\":{},\"space\":{},\"est_sweep_ms\":{:.3},",
                "\"fits_48k_smem\":{},\"note\":\"{}\",\"seed_url\":{},\"neighbors_with_seeds\":{},",
                "\"ev_score\":{:.2},\"recommended_track\":\"{}\"}}"
            ),
            idx + 1,
            c.n,
            c.d,
            c.w,
            c.lb,
            c.ub,
            t.gap,
            t.rel_gap,
            t.odd_parity_anomaly,
            prev_json,
            t.space,
            t.est_sweep_ms,
            t.fits_48k_smem,
            json_escape(&c.note),
            href_json,
            nbs,
            t.ev_score,
            json_escape(t.recommended_track),
        ));
        if idx + 1 < targets.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    out
}

pub fn run_triage(
    cache_html: &Path,
    html_override: Option<&Path>,
    out_json: &Path,
    top: usize,
) -> Result<Vec<TriageTarget>, String> {
    let html = fetch_or_load_html(cache_html, html_override)?;
    let all_cells = parse_brouwer_tables(&html);
    let targets = score_open_targets(&all_cells);

    if let Some(parent) = out_json.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("creating {}: {e}", parent.display()))?;
    }
    let src_desc = html_override
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| BROUWER_URL.to_string());
    let json_txt = targets_to_json(&targets, &src_desc);
    fs::write(out_json, json_txt)
        .map_err(|e| format!("writing {}: {e}", out_json.display()))?;

    println!(
        "=== Brouwer Live CWC Triage (n<=32, d in {{8,10,12,14}}) | parsed={} cells, open={} ===",
        all_cells.len(),
        targets.len()
    );
    println!(
        "{:>4} {:<11} {:>6} {:>6} {:>6} {:>6} {:>4} {:>12} {:>7} {:>4} {:>3} {:>6}  {}",
        "Rank",
        "Target",
        "LB",
        "UB",
        "Gap",
        "Rel%",
        "Odd!",
        "C(n,w)",
        "Sweep",
        "SMEM",
        "Nb#",
        "EV",
        "Recommended Track"
    );
    println!("{}", "-".repeat(122));
    for (i, t) in targets.iter().take(top).enumerate() {
        let c = &t.cell;
        let odd = if t.odd_parity_anomaly { "YES" } else { "-" };
        let smem = if t.fits_48k_smem { "OK" } else { "NO" };
        let target_str = format!("A({},{},{})", c.n, c.d, c.w);
        println!(
            "{:>4} {:<11} {:>6} {:>6} {:>6} {:>5.0}% {:>4} {:>12} {:>5.2}ms {:>4} {:>3} {:>6.1}  {}",
            i + 1,
            target_str,
            c.lb,
            c.ub,
            t.gap,
            t.rel_gap * 100.0,
            odd,
            fmt_commas(t.space),
            t.est_sweep_ms,
            smem,
            t.neighbors_with_seeds.len(),
            t.ev_score,
            t.recommended_track
        );
    }
    println!("Saved full triage ranking to {}", out_json.display());
    Ok(targets)
}

/// Verify a candidate record code against live/cached Brouwer table + Rust verifier +
/// independent `scripts/verify_cwc.py`, and write a ready-to-review submission bundle under `out_dir`.
pub fn run_prepare_submission(
    code_path: &Path,
    p: CwcParams,
    cache_html: &Path,
    html_override: Option<&Path>,
    out_dir: &Path,
    dry_run: bool,
) -> Result<(), String> {
    let html = fetch_or_load_html(cache_html, html_override)?;
    let all_cells = parse_brouwer_tables(&html);
    let w_canon = p.w.min(p.n - p.w);
    let cell = all_cells
        .iter()
        .find(|c| c.n == p.n && c.d == p.d && c.w == w_canon)
        .ok_or_else(|| format!("cell A({},{},{}) not found in Brouwer table", p.n, p.d, w_canon))?;

    // 1. Load & verify in pure Rust
    let words = load_seed(code_path, p)?;
    verify_code(p, &words)?;
    let m = words.len() as u64;

    if m <= cell.lb && !dry_run {
        return Err(format!(
            "Code size M={m} does NOT beat current Brouwer LB={} for A({},{},{}) (UB={}). Pass --dry-run to test packaging anyway.",
            cell.lb, p.n, p.d, p.w, cell.ub
        ));
    }

    // 2. Independent verification via scripts/verify_cwc.py (positional: n d w code_file)
    let py_out = Command::new("python3")
        .args([
            "scripts/verify_cwc.py",
            &p.n.to_string(),
            &p.d.to_string(),
            &p.w.to_string(),
            &code_path.display().to_string(),
        ])
        .output()
        .map_err(|e| format!("failed to run scripts/verify_cwc.py: {e}"))?;
    if !py_out.status.success() {
        let stderr = String::from_utf8_lossy(&py_out.stderr);
        let stdout = String::from_utf8_lossy(&py_out.stdout);
        return Err(format!(
            "scripts/verify_cwc.py FAILED ({}):\n{stdout}\n{stderr}",
            py_out.status
        ));
    }
    let py_stdout = String::from_utf8_lossy(&py_out.stdout).trim().to_string();

    // 3. Structural diagnostics
    let hull = AffineHullF2::from_seed(&words);
    let st = analyze_structure(&words, &hull);

    // 4. Write clean Brouwer $BASE=16 file, SHA256SUMS, and plain-text email draft
    let pkg_dir = out_dir.join(format!("a{}_{}_{}_M{}", p.n, p.d, p.w, m));
    fs::create_dir_all(&pkg_dir)
        .map_err(|e| format!("creating {}: {e}", pkg_dir.display()))?;
    let hex_name = format!("a{}.{}.{}.{}H", p.n, p.d, p.w, m);
    let hex_path = pkg_dir.join(&hex_name);
    save_canonical_hex(&hex_path, p, &words)?;

    let hex_bytes = fs::read(&hex_path)
        .map_err(|e| format!("reading {}: {e}", hex_path.display()))?;
    let hex_sha = sha256_hex(&hex_bytes);
    let sums_path = pkg_dir.join("SHA256SUMS");
    fs::write(&sums_path, format!("{hex_sha}  {hex_name}\n"))
        .map_err(|e| format!("writing {}: {e}", sums_path.display()))?;

    let (now_utc, _) = utc_now_iso_and_epoch();
    let dist_summary: Vec<String> = st
        .dist_hist
        .iter()
        .map(|(dist, cnt)| format!("d={dist}: {cnt}"))
        .collect();
    let status_banner = if m > cell.lb {
        format!("NEW LOWER BOUND: A({},{},{}) >= {m} (improves previous LB={} by +{}, UB={})", p.n, p.d, p.w, cell.lb, m - cell.lb, cell.ub)
    } else {
        format!("DRY-RUN PACKAGE (M={m} <= current LB={}, UB={})", cell.lb, cell.ub)
    };
    let draft = format!(
        concat!(
            "Subject: Improved lower bound A({n},{d},{w}) >= {m}\n",
            "Date (UTC): {now_utc}\n",
            "Status: {status_banner}\n",
            "NOTE: Review carefully before manually sending. Never auto-submitted.\n\n",
            "Dear Prof. Brouwer,\n\n",
            "We have found a binary constant-weight code of length n={n}, minimum Hamming\n",
            "distance d={d}, and constant weight w={w} with M={m} codewords, improving the\n",
            "previous lower bound of {old_lb} in Andw.html (upper bound {ub}).\n\n",
            "Attached / packaged file: {hex_name} ($BASE=16 format, sorted ascending)\n",
            "SHA-256: {hex_sha}\n\n",
            "Verification summary:\n",
            "  - Internal Rust O(M^2) verifier: PASS (M={m}, weight={w}, min_dist>={d}, duplicates=0)\n",
            "  - Independent Python verifier (scripts/verify_cwc.py): PASS\n",
            "    {py_stdout}\n",
            "  - Pairwise distance distribution: {dist_line}\n",
            "  - GF(2) affine hull dim: {hull_dim} (linear rank: {lin_rank})\n",
            "  - Non-mod-4 pairs: {nm4}\n",
            "  - Solver source_tree_sha256: {src_sha}\n\n",
            "Best regards,\n"
        ),
        n = p.n,
        d = p.d,
        w = p.w,
        m = m,
        now_utc = now_utc,
        status_banner = status_banner,
        old_lb = cell.lb,
        ub = cell.ub,
        hex_name = hex_name,
        hex_sha = hex_sha,
        py_stdout = py_stdout,
        dist_line = dist_summary.join(", "),
        hull_dim = st.hull_dim,
        lin_rank = st.linear_rank,
        nm4 = st.non_mod4_pairs,
        src_sha = source_tree_sha256(),
    );
    let draft_path = pkg_dir.join("email_draft.txt");
    fs::write(&draft_path, draft)
        .map_err(|e| format!("writing {}: {e}", draft_path.display()))?;

    println!("=== Submission Package Prepared ===");
    println!("  {status_banner}");
    println!("  Code file:   {}", hex_path.display());
    println!("  SHA256SUMS:  {} ({hex_sha})", sums_path.display());
    println!("  Email draft: {}", draft_path.display());
    Ok(())
}

fn parse_cycle_perm(line: &str, n: usize) -> Result<Vec<usize>, String> {
    let mut perm: Vec<usize> = (0..n).collect();
    let mut rest = line;
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else {
            return Err(format!("unclosed '(' in cycle permutation: {line}"));
        };
        let inside = &after[..close];
        let elems: Vec<usize> = inside
            .split(',')
            .filter(|t| !t.trim().is_empty())
            .map(|t| {
                t.trim()
                    .parse::<usize>()
                    .map_err(|e| format!("bad cycle index `{t}`: {e}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for &idx in &elems {
            if idx >= n {
                return Err(format!("cycle index {idx} >= n={n}"));
            }
        }
        if elems.len() > 1 {
            for i in 0..elems.len() {
                perm[elems[i]] = elems[(i + 1) % elems.len()];
            }
        }
        rest = &after[close + 1..];
    }
    Ok(perm)
}

#[inline]
fn apply_perm_u32(word: u32, perm: &[usize]) -> u32 {
    let mut out = 0u32;
    for (i, &dst) in perm.iter().enumerate() {
        if ((word >> i) & 1) != 0 {
            out |= 1u32 << dst;
        }
    }
    out
}

fn parse_raw_word(s: &str, n: u32, force_hex: bool) -> Result<u32, String> {
    if !force_hex && s.len() == n as usize && s.bytes().all(|b| b == b'0' || b == b'1') {
        u32::from_str_radix(s, 2).map_err(|e| format!("bad binary word `{s}`: {e}"))
    } else {
        u32::from_str_radix(s, 16).map_err(|e| format!("bad hex word `{s}`: {e}"))
    }
}

fn expand_bfs_orbits(base_words: &[u32], perms: &[Vec<usize>]) -> Vec<u32> {
    use std::collections::{HashSet, VecDeque};
    let mut seen: HashSet<u32> = HashSet::with_capacity(base_words.len() * 16);
    let mut q: VecDeque<u32> = VecDeque::new();
    for &w in base_words {
        if seen.insert(w) {
            q.push_back(w);
        }
    }
    while let Some(cur) = q.pop_front() {
        for perm in perms {
            let nxt = apply_perm_u32(cur, perm);
            if seen.insert(nxt) {
                q.push_back(nxt);
            }
        }
    }
    let mut out: Vec<u32> = seen.into_iter().collect();
    out.sort_unstable();
    out
}

/// Parse a raw Brouwer seed (`$BASE=16`, `$EXEC orbit`, `$EXEC cycle [blocks...]`, or raw binary/hex),
/// verify it as a valid `(n, d, w)` CWC, optionally write canonical sorted `$BASE=16` hex to `out_path`,
/// and print a compact JSON manifest entry including SHA-256 checksums and GF(2) `hull_dim`.
pub fn run_normalize_seed(
    in_path: &Path,
    out_path: Option<&Path>,
    p: CwcParams,
    url: Option<&str>,
) -> Result<(), String> {
    let raw_bytes =
        fs::read(in_path).map_err(|e| format!("reading {}: {e}", in_path.display()))?;
    let raw_sha = sha256_hex(&raw_bytes);
    let text = String::from_utf8(raw_bytes)
        .map_err(|e| format!("non-UTF8 seed {}: {e}", in_path.display()))?;
    let lines: Vec<&str> = text
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if lines.is_empty() {
        return Err(format!("empty seed file {}", in_path.display()));
    }

    let first = lines[0];
    let n = p.n as usize;
    let words: Vec<u32> = if first.starts_with("$EXEC orbit") {
        let mut perms: Vec<Vec<usize>> = Vec::new();
        let mut base_words: Vec<u32> = Vec::new();
        let mut in_words = false;
        for &l in &lines[1..] {
            if l == ".." {
                in_words = true;
                continue;
            }
            if !in_words {
                if l.contains('(') {
                    perms.push(parse_cycle_perm(l, n)?);
                }
            } else {
                base_words.push(parse_raw_word(l, p.n, false)?);
            }
        }
        expand_bfs_orbits(&base_words, &perms)
    } else if first.starts_with("$EXEC cycle") {
        let parts: Vec<&str> = first.split_whitespace().collect();
        let blocks: Vec<usize> = if parts.len() <= 2 {
            vec![n]
        } else {
            parts[2..]
                .iter()
                .map(|t| t.parse::<usize>().map_err(|e| format!("bad cycle block `{t}`: {e}")))
                .collect::<Result<Vec<_>, _>>()?
        };
        let sum: usize = blocks.iter().sum();
        if sum != n {
            return Err(format!("$EXEC cycle blocks {blocks:?} sum to {sum} != n={n}"));
        }
        let mut perm: Vec<usize> = (0..n).collect();
        let mut pos = 0usize;
        for blen in blocks {
            for i in 0..blen {
                let src_str = pos + i;
                let dst_str = pos + ((i + 1) % blen);
                perm[n - 1 - src_str] = n - 1 - dst_str;
            }
            pos += blen;
        }
        let mut base_words = Vec::new();
        for &l in &lines[1..] {
            base_words.push(parse_raw_word(l, p.n, false)?);
        }
        expand_bfs_orbits(&base_words, &[perm])
    } else if first.starts_with("$BASE=16") {
        let mut out = Vec::with_capacity(lines.len().saturating_sub(1));
        for &l in &lines[1..] {
            if l.starts_with('$') {
                continue;
            }
            out.push(parse_raw_word(l, p.n, true)?);
        }
        out.sort_unstable();
        out.dedup();
        out
    } else {
        let mut out = Vec::with_capacity(lines.len());
        for &l in &lines {
            if l.starts_with('$') {
                continue;
            }
            out.push(parse_raw_word(l, p.n, false)?);
        }
        out.sort_unstable();
        out.dedup();
        out
    };

    verify_code(p, &words)?;
    let hull = AffineHullF2::from_seed(&words);
    let st = analyze_structure(&words, &hull);

    let file_path = out_path.unwrap_or(in_path);
    if let Some(op) = out_path {
        save_canonical_hex(op, p, &words)?;
    }
    let file_bytes =
        fs::read(file_path).map_err(|e| format!("reading {}: {e}", file_path.display()))?;
    let file_sha = sha256_hex(&file_bytes);

    let mut canon = String::with_capacity(words.len() * 9);
    for &w in &words {
        canon.push_str(&format!("{w:08x}\n"));
    }
    let canonical_sha = sha256_hex(canon.as_bytes());
    let url_json = match url {
        Some(u) => format!("\"{}\"", json_escape(u)),
        None => "null".to_string(),
    };
    println!(
        "{{\"n\":{},\"d\":{},\"w\":{},\"size\":{},\"hull_dim\":{},\"linear_rank\":{},\"url\":{},\"file\":\"{}\",\"raw_sha256\":\"{}\",\"file_sha256\":\"{}\",\"canonical_sha256\":\"{}\"}}",
        p.n,
        p.d,
        p.w,
        words.len(),
        st.hull_dim,
        st.linear_rank,
        url_json,
        json_escape(&file_path.display().to_string()),
        raw_sha,
        file_sha,
        canonical_sha,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_synthetic_brouwer_html_and_flags_odd_parity() {
        let html = r#"
        <h1><a name="d12">Bounds on A(n,12,w)</a></h1>
        <table border="1">
        <tr><th>n\w</th><th>12</th><th>13</th><th>14</th><th>15</th></tr>
        <tr>
          <th>31</th>
          <td>310<sup>s</sup>-679<sup>Po</sup></td>
          <td><a href="cwc/d12/a31.12.13.400H">400</a><sup>CXY</sup>-958<sup>Po</sup></td>
          <td><a href="cwc/d12/a31.12.14.510H">510</a><sup>CXY</sup>-1238<sup>Po</sup></td>
          <td><a href="cwc/d12/a31.12.15.572H">572</a><sup>s</sup>-1435<sup>Po</sup></td>
        </tr>
        <tr>
          <th>32</th>
          <td><a href="cwc/d12/a32.12.12.496H">496</a><sup>BCH</sup>-952<sup>Po</sup></td>
          <td><a href="cwc/d12/a32.12.13.441H">441</a><sup>Sta</sup>-1497<sup>Po</sup></td>
          <td><a href="cwc/d12/a32.12.14.900H">900</a><sup>CXY</sup>-2140<sup>Po</sup></td>
          <td><a href="cwc/d12/a32.12.15.646H">646</a><sup>Doe</sup>-2511<sup>L</sup></td>
        </tr>
        <tr><th>n/w</th><th>12</th><th>13</th><th>14</th><th>15</th></tr>
        </table>
        <h1><a name="d14">Bounds on A(n,14,w)</a></h1>
        "#;
        let cells = parse_brouwer_tables(html);
        assert_eq!(cells.len(), 8);
        let ranked = score_open_targets(&cells);
        let c32_13 = ranked
            .iter()
            .find(|t| t.cell.n == 32 && t.cell.w == 13)
            .unwrap();
        assert_eq!(c32_13.cell.lb, 441);
        assert_eq!(c32_13.cell.ub, 1497);
        assert!(c32_13.odd_parity_anomaly);
        assert_eq!(c32_13.prev_w_lb, Some(496));
        assert!(c32_13.fits_48k_smem);
        assert!(c32_13.neighbors_with_seeds.len() >= 1);
    }
}
