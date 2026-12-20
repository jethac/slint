// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-4.0

use std::sync::LazyLock;

#[cfg(feature = "fork-harness")]
pub mod fork_harness;

use regex::Regex;

/// The value of `SLINT_ENABLE_EXPERIMENTAL_FEATURES` that enables every experimental feature.
pub const ALL_EXPERIMENTAL_FEATURES: &str = "interfaces,shadowable,closures,named-slots,match,custom-mouse-cursor,component-container,new-with-existing-window,testable,internal-types";

#[test]
fn all_experimental_features_are_listed() {
    assert_eq!(
        ALL_EXPERIMENTAL_FEATURES,
        i_slint_compiler::ExperimentalFeatures::all().to_string()
    );
}

pub struct TestCase {
    pub absolute_path: std::path::PathBuf,
    pub relative_path: std::path::PathBuf,
    pub requested_style: Option<&'static str>,
}

impl TestCase {
    /// Return a string which is a valid C++/Rust identifier
    pub fn identifier(&self) -> String {
        let mut result = self
            .relative_path
            .with_extension("")
            .to_string_lossy()
            .replace([std::path::MAIN_SEPARATOR, '-'], "_");
        if let Some(requested_style) = &self.requested_style {
            result.push('_');
            result.push_str(requested_style);
        }
        result
    }

    /// Returns true if the test case should be ignored for the specified driver.
    pub fn is_ignored(&self, driver: &str) -> bool {
        let source = std::fs::read_to_string(&self.absolute_path).unwrap();
        extract_ignores(&source).collect::<Vec<_>>().contains(&driver)
    }
}

const STYLES: [&str; 5] = ["fluent", "material", "cupertino", "cosmic", "qt"];

/// `SLINT_TEST_FILTER` splits on commas: a case is selected when its path
/// relative to the case root contains any of the listed substrings. An unset
/// or empty variable selects every case. The path is matched with `/`
/// separators so a filter works the same on Windows and Unix.
pub fn test_filter_matches(filter: Option<&str>, relative_path: &str) -> bool {
    let Some(filter) = filter else { return true };
    let normalized = relative_path.replace('\\', "/");
    let parts: Vec<&str> =
        filter.split(',').map(str::trim).filter(|part| !part.is_empty()).collect();
    parts.is_empty() || parts.iter().any(|part| normalized.contains(part))
}

/// Returns a list of all the `.slint` files in the subfolders e.g. `tests/cases` .
pub fn collect_test_cases(sub_folders: &str) -> std::io::Result<Vec<TestCase>> {
    let mut results = Vec::new();

    println!("cargo:rerun-if-env-changed=DEP_I_SLINT_BACKEND_QT_SUPPORTS_NATIVE_STYLE");
    let qt_supported =
        std::env::var("DEP_I_SLINT_BACKEND_QT_SUPPORTS_NATIVE_STYLE").unwrap_or_default() == "1";
    let mut all_styles: Vec<&str> =
        STYLES.into_iter().filter(|style| *style != "qt" || qt_supported).collect();

    println!("cargo:rerun-if-env-changed=SLINT_TEST_STYLES");
    if let Ok(styles) = std::env::var("SLINT_TEST_STYLES")
        && !styles.is_empty()
    {
        let requested: Vec<&str> = styles.split(',').map(str::trim).collect();
        // The same list applies to every driver, and some can't use qt even where Qt is
        // installed, so only reject names that aren't styles at all.
        if let Some(unknown) = requested.iter().find(|style| !STYLES.contains(style)) {
            panic!("Unknown style '{unknown}' in SLINT_TEST_STYLES, expected some of {STYLES:?}");
        }
        all_styles.retain(|style| requested.contains(style));
    }

    let case_root_dir: std::path::PathBuf =
        [env!("CARGO_MANIFEST_DIR"), "..", "..", sub_folders].iter().collect();

    println!("cargo:rerun-if-env-changed=SLINT_TEST_FILTER");
    let filter = std::env::var("SLINT_TEST_FILTER").ok();

    for entry in walkdir::WalkDir::new(case_root_dir.clone()).follow_links(true) {
        let entry = entry?;
        if entry.file_type().is_dir() {
            println!("cargo:rerun-if-changed={}", entry.into_path().display());
            continue;
        }
        let absolute_path = entry.into_path();
        let relative_path =
            std::path::PathBuf::from(absolute_path.strip_prefix(&case_root_dir).unwrap());
        if !test_filter_matches(filter.as_deref(), relative_path.to_str().unwrap()) {
            continue;
        }
        if let Some(ext) = absolute_path.extension()
            && (ext == "60" || ext == "slint")
        {
            let styles_to_test: Vec<&'static str> = if relative_path.starts_with("widgets") {
                let style_ignores =
                    extract_ignores(&std::fs::read_to_string(&absolute_path).unwrap())
                        .filter_map(|ignore| ignore.strip_prefix("style-").map(ToString::to_string))
                        .collect::<Vec<_>>();

                all_styles
                    .iter()
                    .filter(|available_style| {
                        !style_ignores.iter().any(|ignored_style| *available_style == ignored_style)
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            } else {
                vec![""]
            };
            results.extend(styles_to_test.into_iter().map(|style| TestCase {
                absolute_path: absolute_path.clone(),
                relative_path: relative_path.clone(),
                requested_style: if style.is_empty() { None } else { Some(style) },
            }));
        }
    }
    Ok(results)
}

/// A test functions looks something like
/// ````text
/// /*
///   ```cpp optional_name
///   TestCase instance;
///   assert(instance.x.get() == 0);
///   ```
/// */
/// ````
pub struct TestFunction<'a> {
    /// In the example above: `cpp`
    pub language_id: &'a str,
    /// In the example above: `optional_name`
    pub name: Option<&'a str>,
    /// The content of the test function
    pub source: &'a str,
}

/// Extract the test functions from the source of a test case.
///
/// Panics if a fence line has anything other than an identifier after the language.
pub fn extract_test_functions(source: &str) -> impl Iterator<Item = TestFunction<'_>> {
    static RX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?sU)\r?\n```([a-z][a-z.]*?)([^\r\n]*?)\r?\n(.+)\r?\n```\r?\n").unwrap()
    });
    static NAME_RX: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[ \t]+([A-Za-z_][A-Za-z0-9_]*)[ \t]*$").unwrap());
    RX.captures_iter(source).map(|mat| {
        let language_id = mat.get(1).unwrap().as_str();
        let info = mat.get(2).unwrap().as_str();
        let name = (!info.trim().is_empty()).then(|| {
            let name = NAME_RX.captures(info).unwrap_or_else(|| {
                panic!("Invalid test block name after ```{language_id}: '{info}'")
            });
            name.get(1).unwrap().as_str()
        });
        TestFunction { language_id, name, source: mat.get(3).unwrap().as_str() }
    })
}

#[test]
fn test_extract_test_functions() {
    let source = r"
/*
```cpp
auto xx = 0;
auto yy = 0;
```

```rust some_name
let xx = 0;
let yy = 0;
```
*/
";
    let mut r = extract_test_functions(source);

    let r1 = r.next().unwrap();
    assert_eq!(r1.language_id, "cpp");
    assert_eq!(r1.name, None);
    assert_eq!(r1.source, "auto xx = 0;\nauto yy = 0;");

    let r2 = r.next().unwrap();
    assert_eq!(r2.language_id, "rust");
    assert_eq!(r2.name, Some("some_name"));
    assert_eq!(r2.source, "let xx = 0;\nlet yy = 0;");
}

#[test]
#[should_panic(expected = "Invalid test block name")]
fn test_extract_test_functions_invalid_name() {
    extract_test_functions("/*\n```rust not-a-name\nfoo\n```\n*/\n").for_each(drop);
}

#[test]
fn test_extract_test_functions_win() {
    let source = "/*\r\n```cpp\r\nfoo\r\nbar\r\n```\r\n*/\r\n";
    let mut r = extract_test_functions(source);
    let r1 = r.next().unwrap();
    assert_eq!(r1.language_id, "cpp");
    assert_eq!(r1.source, "foo\r\nbar");
}

/// Extract extra include paths from a comment in the source if present.
pub fn extract_include_paths(source: &str) -> impl Iterator<Item = &'_ str> {
    static RX: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"//include_path:\s*(.+)\s*\n").unwrap());
    RX.captures_iter(source).map(|mat| mat.get(1).unwrap().as_str().trim())
}

#[test]
fn test_extract_include_paths() {
    assert!(extract_include_paths("something").next().is_none());

    let source = r"
    //include_path: ../first
    //include_path: ../second
    Blah {}
";

    let r = extract_include_paths(source).collect::<Vec<_>>();
    assert_eq!(r, ["../first", "../second"]);

    // Windows \r\n
    let source = "//include_path: ../first\r\n//include_path: ../second\r\nBlah {}\r\n";
    let r = extract_include_paths(source).collect::<Vec<_>>();
    assert_eq!(r, ["../first", "../second"]);
}

/// Extract extra library paths from a comment in the source if present.
pub fn extract_library_paths(source: &str) -> impl Iterator<Item = (&'_ str, &'_ str)> {
    static RX: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"//library_path\((.+)\):\s*(.+)\s*\n").unwrap());
    RX.captures_iter(source)
        .map(|mat| (mat.get(1).unwrap().as_str().trim(), mat.get(2).unwrap().as_str().trim()))
}

#[test]
fn test_extract_library_paths() {
    use std::collections::HashMap;

    assert!(extract_library_paths("something").next().is_none());

    let source = r"
    //library_path(first): ../first/lib.slint
    //library_path(second): ../second/lib.slint
    Blah {}
";

    let r = extract_library_paths(source).collect::<HashMap<_, _>>();
    assert_eq!(
        r,
        HashMap::from([("first", "../first/lib.slint"), ("second", "../second/lib.slint")])
    );
}

/// The extra checks the Material parity harness (`tests/screenshots/cases/material/`)
/// runs for a case, declared with `//PARITY=<kind>` markers in the case source:
///
/// - `//PARITY=static` — compare the render against the Jetpack Compose reference in
///   `ui-libraries/material/parity/compose/references/`, plus a strict check against
///   the Slint self-references the normal screenshot tests write.
/// - `//PARITY=motion` — same, but advance the mocked animation clock to each
///   `//TIMES=` timestamp (ms since case creation) and capture a frame plus a
///   property trace per timestamp.
/// - `//PARITY=negative` — the case is intentionally wrong; the test passes only
///   when the layered comparator rejects it.
/// - `//PARITY=xfail:<reason>` — a known divergence the harness must report,
///   not absorb: the test passes only while the comparison finds at least one
///   difference (an unexpected pass fails, so the marker can't outlive the
///   divergence it names). Prefixed with a driver scope —
///   `//PARITY=xfail:software:<reason>` — the divergence is expected only on
///   that driver (e.g. a clip mode a renderer lacks); on every other driver
///   the case must pass clean.
///
/// Optional markers:
/// - `//TIMES=0,64,128` — motion capture timestamps (required for `motion`).
/// - `//TRACE_PROPS=p1,p2` — names of `out property`s on the case component to
///   record in the trace (numbers, colors, bools, strings).
/// - `//TRACE_ELEMENTS=id1,id2` — element ids whose x/y/width/height/opacity are
///   recorded in the trace (found with `ElementQuery::match_id`). An entry of
///   the form `parent>child` instead records every descendant of `parent`
///   whose id ends with `::child`, indexed in tree order as
///   `parent>child0`, `parent>child1`, … — for unnamed repeated children
///   inside a component (e.g. menu items), which a single id can't reach.
/// - `//TRACE_ITEMS=group0:item,group1:item` — children inside element
///   `group0` whose local id is `item` (one entry per repeater instance) are
///   recorded as `group0item0`, `group0item1`, … — the same convention the
///   Compose emitter uses for repeated container items. Use it for repeated
///   children, which share one qualified id and so cannot be named in
///   `//TRACE_ELEMENTS=`. When a container can emit items under more than
///   one element id (e.g. two mutually exclusive `for` loops), the alternates
///   are joined with `+` — `group0:item+radio_item` — and recorded under the
///   first name.
/// - `//ACTION=move:x,y` / `//ACTION=press:x,y` / `//ACTION=release:x,y` —
///   pointer input dispatched to the window before the case is rendered, in
///   declaration order (logical coordinates).
/// - `//ACTION=key:Tab` — a named key press+release (`Key::Tab`, `Key::Backtab`,
///   or a character). Keyboard input moves focus without moving the pointer, so
///   `focused` widgets stay focused while the pointer hovers or presses another.
/// - `//DENSITIES=1,2` — the densities the case is rendered and compared at
///   (default: `1,2`).
/// - `//PARITY_EPS=8` — per-channel strict-pixel tolerance override; only use
///   with a comment on the case explaining why this case needs it.
/// - `//PARITY_TEXT_EPS=56` — mean-diff bound per text cell, in d1 device px
///   (scaled by density); use for platform font-rasterization drift that
///   `//PARITY_EPS=` cannot cover because it sits inside text-classified
///   pixels. Only use with a comment on the case explaining why.
/// - `//MASK_INNER=id@t1,t2` — at the listed timestamps the element's
///   interior is excluded from pixel comparison (overlay ink mid-flight,
///   e.g. a ripple whose coverage is implementation detail); its boundary
///   band still compares strictly. One line per element, may repeat.
/// - `//MASK_DECOR=id@t1,t2` — at the listed timestamps the element's
///   decoration outside its silhouette (a drop shadow, a blur) is not
///   comparable on the reference engine; the corner zones fall back to
///   the normal decoration band. One line per element, may repeat. An
///   optional `+N` after the id (`//MASK_DECOR=fab+12@2000`) widens the
///   decoration band to `N` dp for decorations that spill further than
///   [`DECORATION_MARGIN_DP`] — a big elevation shadow, for instance.
/// - `//MASK_SHADOW=id@t1,t2` — at the listed timestamps an elevation
///   shadow's spill outside the element's bounds is excluded: the
///   reference engine and the Skia renderer draw the Android
///   ambient + spot recipe with different light parameters, so the
///   halo pixels are engine-divergent (the recipe itself is covered by
///   the renderer's `draw_shadow` tests); the silhouette and interior
///   still compare strictly. One line per element, may repeat.
/// - `//XFAIL_TEXT=<reason>` — the text-width layer accepts Slint's
///   ceil-quantized text widths (the tracked divergence the reason names,
///   e.g. `issue #28`): `sw − unhinted advance` may land anywhere in
///   `(−0.15, 1.15]`. Without the marker the bound is 0.5 px —
///   `(−0.15, 0.65]`. A drift past a whole pixel fails either way. An
///   optional driver scope — `//XFAIL_TEXT=skia,software:<reason>` —
///   applies the marker only on the listed drivers, like `PARITY=xfail`;
///   a `driver@platform` token narrows one entry to the test host's OS.
/// - `//TEXT_DILATE=<dp>` — widens the `Text`/`TextInput` ink mask by `dp`
///   logical px on top of the built-in 2 device px, for cases whose
///   structure derives from a measured text width (an outlined text
///   field's label-notch edge, which tracks `labelWidth`). The engines'
///   glyph metrics differ by a fraction of a px, so a notch edge can sit
///   a device px off while every ink cell still verifies. Only use with
///   a comment on the case explaining why.
/// - `//XFAIL_SILHOUETTE=<reason>` — on the software driver the
///   `//MASK_INNER=` silhouette findings are an expected divergence (the
///   reason names the tracked gap, e.g. `issue #6` for the axis-aligned
///   clip). A marked case that comes back with zero findings fails — the
///   divergence is gone and the marker must be removed.
/// - `//PHASE_TOL_MS=<ms>` — bound the anim-launch phase window: upstream
///   launches per-item springs from a coroutine dispatched inside a layout
///   pass (one frame of pipeline latency, on top of the clock offset #27
///   tracks), while Slint starts them the instant the gating binding flips.
///   The marker widens element and text *position* comparisons to the best
///   Compose frame within `±<ms>` — the trajectory still has to match; only
///   the launch quantum is tolerated. Settle frames, intrinsic metrics
///   (`w`/`h`/`opacity`, prop values) and the strict pixel layer's
///   disagreement band stay identical-timestamp.
/// - `//TICK_MS=<ms>` — advance the mock clock in `<ms>` steps between
///   samples instead of one jump. `mock_elapsed_time` is the engine's
///   frame — it updates animated bindings and runs `changed` handlers —
///   so a jump past a threshold pins a downstream binding (an integer
///   stagger gating item springs) to the sampled time rather than the
///   instant it crossed. Ticking costs precision on closed-form springs
///   whose mid-flight crossings feed `changed` writes, so only scenes
///   that need the cadence declare it.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ParityMarkers {
    /// `Some("static"|"motion"|"negative")` when a `//PARITY=` marker is present.
    pub parity: Option<String>,
    pub times: Vec<u64>,
    pub trace_props: Vec<String>,
    pub trace_elements: Vec<String>,
    pub actions: Vec<ParityAction>,
    pub densities: Vec<u32>,
    pub eps: Option<f32>,
    /// `//PARITY_TEXT_EPS=` — per-case mean-diff bound for text cells.
    pub text_eps: Option<f32>,
    /// `PARITY=negative` cases declare what they get wrong after a `:`.
    pub negative_note: Option<String>,
    /// `PARITY=xfail` cases name the tracked divergence after a `:`.
    pub xfail_note: Option<String>,
    /// Non-empty when `PARITY=xfail` was scoped to specific drivers —
    /// `xfail:software:<reason>` expects the divergence only on `software`.
    /// A `driver@platform` token (`std::env::consts::OS` names:
    /// `windows`, `macos`, `linux`) scopes one driver to a single test-host
    /// OS for platform-specific rasterization drift.
    pub xfail_renderers: Vec<String>,
    /// `//XFAIL_TEXT=<reason>` marks the text-width layer's ceil-quantization
    /// window an expected divergence rather than a failure.
    pub xfail_text: Option<String>,
    /// Non-empty when `XFAIL_TEXT` was scoped to specific drivers —
    /// `//XFAIL_TEXT=skia,software:<reason>` relaxes the text layer only
    /// there, keeping the others strict. A `driver@platform` token
    /// (`//XFAIL_TEXT=skia@windows:<reason>`) narrows the scope to one
    /// test-host OS (`std::env::consts::OS`: `windows`, `macos`, `linux`)
    /// for platform-specific rasterizer drift such as per-OS font metric
    /// quantization. An optional `*N` at the end of
    /// the scope — `//XFAIL_TEXT=*1.5: <reason>` or
    /// `//XFAIL_TEXT=skia,femtovg*1.5: <reason>` — multiplies the relaxed
    /// per-cell bound for cases whose ink displacement runs larger than
    /// the calibrated default (a row item's position inherits every
    /// earlier label's width drift).
    pub xfail_text_renderers: Vec<String>,
    /// `> 1.0` when `//XFAIL_TEXT=` carried a `*N` bound multiplier. The
    /// scale also widens the text ink mask's dilation (2px × N) — the drift
    /// it names moves ink past the default apron.
    pub xfail_text_scale: f64,
    /// `//XFAIL_SILHOUETTE=<reason>` marks the software driver's
    /// `//MASK_INNER=` silhouette findings an expected divergence rather
    /// than a failure; zero findings re-arms the check.
    pub xfail_silhouette: Option<String>,
    /// `//TEXT_DILATE=<dp>` — extra logical-px dilation of the `Text` /
    /// `TextInput` ink mask, for structure whose position derives from a
    /// measured text width (see the marker docs above).
    pub text_dilate: Option<f64>,
    /// `(container-id, local-child-ids)` pairs from `//TRACE_ITEMS=`
    /// markers: the container's repeated children with any listed local id
    /// are recorded as `<container-id><first-id><i>` in tree order.
    pub trace_items: Vec<(String, Vec<String>)>,
    /// `(element-id, t_ms)` pairs from `//MASK_INNER=` markers.
    pub mask_inner: Vec<(String, u64)>,
    /// `(element-id, t_ms, margin)` triples from `//MASK_DECOR=` markers;
    /// `margin` is `Some(dp)` when the marker carried a `+dp` override.
    pub mask_decor: Vec<(String, u64, Option<f64>)>,
    /// `(element-id, t_ms)` pairs from `//MASK_SHADOW=` markers.
    pub mask_shadow: Vec<(String, u64)>,
    /// `//PHASE_TOL_MS=` — the anim-launch phase window, 0 unless marked.
    pub phase_tol_ms: u64,
    /// `//TICK_MS=` — advance the mock clock in `<ms>` steps instead of one
    /// jump, so `changed` handlers and integer-gated bindings fire at the
    /// instant they would under a real frame cadence. 0 jumps straight to
    /// each sampled time (the default, and the right mode for springs whose
    /// closed-form trajectory must not observe intermediate crossings).
    pub tick_ms: u64,
}

/// One `//ACTION=` input step. `at_ms` is the dispatch time within the
/// frame sequence: `0` (no `@` suffix) fires right after the pre-gesture
/// baseline frame; a later value fires at that mock-clock time so a gesture
/// sequence can play out across the timed frames.
#[derive(Debug, Clone, PartialEq)]
pub enum ParityAction {
    Move {
        x: f32,
        y: f32,
        at_ms: u64,
    },
    Press {
        x: f32,
        y: f32,
        at_ms: u64,
    },
    Release {
        x: f32,
        y: f32,
        at_ms: u64,
    },
    /// A named key (`Tab`, `Backtab`, `Escape`, ...) dispatched as a
    /// press+release pair; anything else is dispatched as the literal text.
    Key {
        name: String,
        at_ms: u64,
    },
}

impl ParityAction {
    pub fn at_ms(&self) -> u64 {
        match *self {
            Self::Move { at_ms, .. }
            | Self::Press { at_ms, .. }
            | Self::Release { at_ms, .. }
            | Self::Key { at_ms, .. } => at_ms,
        }
    }
}

/// Whether a scope token names a driver — `driver` on every platform, or
/// `driver@platform` only on the test host's `std::env::consts::OS`
/// (`skia@windows`): a rasterizer can diverge per-platform when its font
/// backend differs (DirectWrite-era skia on Windows vs freetype on Linux).
fn scope_token_is_driver(token: &str, drivers: &[&str]) -> bool {
    let (driver, platform) =
        token.trim().split_once('@').map_or((token.trim(), None), |(d, p)| (d, Some(p)));
    drivers.contains(&driver) && platform.is_none_or(|p| ["windows", "macos", "linux"].contains(&p))
}

/// Extract the parity markers listed on [`ParityMarkers`] from a case's source.
pub fn extract_parity(source: &str) -> ParityMarkers {
    let csv = |needle: &str| -> Vec<String> {
        source
            .find(needle)
            .map(|p| {
                let rest = &source[p + needle.len()..];
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                rest[..end]
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };

    let parity = source.find("//PARITY=").map(|p| {
        let rest = &source[p + "//PARITY=".len()..];
        let end = rest.find('\n').unwrap_or(rest.len());
        rest[..end].trim().to_string()
    });
    let mut xfail_text_renderers = Vec::new();
    let mut xfail_text_scale = 1.0;
    let (parity, negative_note, xfail_note, xfail_renderers) =
        match parity.as_deref().map(str::trim) {
            Some(v) if v.starts_with("negative") => (
                Some("negative".to_string()),
                v.split_once(':').map(|(_, n)| n.trim().to_string()),
                None,
                Vec::new(),
            ),
            Some(v) if v.starts_with("xfail") => {
                // `xfail[:<driver>[,<driver>…]]: <reason>` — an optional scope of
                // known driver names limits where the divergence is expected; a
                // `driver@platform` token narrows further to one test-host OS.
                const DRIVERS: &[&str] = &["software", "skia", "femtovg", "interpreter"];
                let note = v.split_once(':').map(|(_, n)| n.trim()).unwrap_or("");
                let (renderers, reason) = match note.split_once(':') {
                    Some((scope, reason))
                        if !scope.is_empty()
                            && scope.split(',').all(|d| scope_token_is_driver(d, DRIVERS)) =>
                    {
                        (
                            scope.split(',').map(|d| d.trim().to_string()).collect(),
                            reason.trim().to_string(),
                        )
                    }
                    _ => (Vec::new(), note.to_string()),
                };
                (Some("xfail".to_string()), None, (!reason.is_empty()).then_some(reason), renderers)
            }
            Some(v) => (Some(v.to_string()), None, None, Vec::new()),
            None => (None, None, None, Vec::new()),
        };

    let mut actions = Vec::new();
    static ACTION_RX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"//ACTION=\s*([a-z]+)(?:@([0-9.]+))?\s*:\s*(?:([0-9.\-]+)\s*,\s*([0-9.\-]+)|([A-Za-z]+))",
        )
        .unwrap()
    });
    for m in ACTION_RX.captures_iter(source) {
        let at_ms = m.get(2).and_then(|g| g.as_str().parse().ok()).unwrap_or(0);
        let num = |i| m.get(i).unwrap().as_str().parse().unwrap();
        actions.push(match &m[1] {
            "move" => ParityAction::Move { x: num(3), y: num(4), at_ms },
            "press" => ParityAction::Press { x: num(3), y: num(4), at_ms },
            "release" => ParityAction::Release { x: num(3), y: num(4), at_ms },
            "key" => ParityAction::Key { name: m[5].to_string(), at_ms },
            other => {
                panic!("Unknown //ACTION= kind '{other}' (expected move|press|release|key)")
            }
        });
    }

    let densities = {
        let v: Vec<u32> = csv("//DENSITIES=").into_iter().filter_map(|s| s.parse().ok()).collect();
        if v.is_empty() { vec![1, 2] } else { v }
    };

    let eps = source.find("PARITY_EPS=").map(|p| {
        let rest = &source[p + "PARITY_EPS=".len()..];
        rest.find(char::is_whitespace)
            .and_then(|end| rest[..end].parse().ok())
            .expect("Cannot parse PARITY_EPS=")
    });

    let text_eps = source.find("PARITY_TEXT_EPS=").map(|p| {
        let rest = &source[p + "PARITY_TEXT_EPS=".len()..];
        rest.find(char::is_whitespace)
            .and_then(|end| rest[..end].parse().ok())
            .expect("Cannot parse PARITY_TEXT_EPS=")
    });

    let mut mask_inner = Vec::new();
    static MASK_INNER_RX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"//MASK_INNER=\s*([A-Za-z0-9_>-]+)\s*@\s*([0-9,\s]+)").unwrap()
    });
    for m in MASK_INNER_RX.captures_iter(source) {
        for t in m[2].split(',').map(str::trim).filter(|s| !s.is_empty()) {
            mask_inner
                .push((m[1].to_string(), t.parse().expect("Cannot parse //MASK_INNER= timestamp")));
        }
    }

    let mut mask_decor = Vec::new();
    static MASK_DECOR_RX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"//MASK_DECOR=\s*([A-Za-z0-9_>-]+)(?:\s*\+\s*([0-9.]+))?\s*@\s*([0-9,\s]+)")
            .unwrap()
    });
    for m in MASK_DECOR_RX.captures_iter(source) {
        let margin = m
            .get(2)
            .map(|g| g.as_str().parse().expect("Cannot parse //MASK_DECOR= margin override"));
        for t in m[3].split(',').map(str::trim).filter(|s| !s.is_empty()) {
            mask_decor.push((
                m[1].to_string(),
                t.parse().expect("Cannot parse //MASK_DECOR= timestamp"),
                margin,
            ));
        }
    }

    let mut mask_shadow = Vec::new();
    static MASK_SHADOW_RX: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"//MASK_SHADOW=\s*([A-Za-z0-9_>-]+)\s*@\s*([0-9,\s]+)").unwrap()
    });
    for m in MASK_SHADOW_RX.captures_iter(source) {
        for t in m[2].split(',').map(str::trim).filter(|s| !s.is_empty()) {
            mask_shadow.push((
                m[1].to_string(),
                t.parse().expect("Cannot parse //MASK_SHADOW= timestamp"),
            ));
        }
    }

    ParityMarkers {
        parity,
        times: csv("//TIMES=").into_iter().filter_map(|s| s.parse().ok()).collect(),
        trace_props: csv("//TRACE_PROPS="),
        trace_elements: csv("//TRACE_ELEMENTS="),
        actions,
        densities,
        eps,
        text_eps,
        negative_note,
        xfail_note,
        xfail_renderers,
        xfail_text: {
            let marker = source.find("//XFAIL_TEXT=").map(|p| {
                let rest = &source[p + "//XFAIL_TEXT=".len()..];
                let end = rest.find('\n').unwrap_or(rest.len());
                rest[..end].trim().to_string()
            });
            match marker {
                Some(v) => {
                    // `<driver>[,<driver>…]: <reason>` — same scoping as
                    // `PARITY=xfail`: a pre-colon run of known driver names
                    // limits where the marker applies; `driver@platform`
                    // narrows a token to one test-host OS.
                    const DRIVERS: &[&str] = &[
                        "software",
                        "skia",
                        "femtovg",
                        "interpreter",
                        "anyrender",
                        "vello_cpu",
                    ];
                    let (renderers, scale, reason) = match v.split_once(':') {
                        Some((scope, reason)) => {
                            let (drivers_part, scale) = match scope.rsplit_once('*') {
                                Some((d, s)) => {
                                    (d.trim_end_matches(','), s.trim().parse::<f64>())
                                }
                                None => (scope, Ok(1.0)),
                            };
                            let scoped = !drivers_part.is_empty()
                                && drivers_part
                                    .split(',')
                                    .all(|d| scope_token_is_driver(d, DRIVERS));
                            if scoped || (drivers_part.is_empty() && scale.is_ok()) {
                                (
                                    if scoped {
                                        drivers_part
                                            .split(',')
                                            .map(|d| d.trim().to_string())
                                            .collect()
                                    } else {
                                        Vec::new()
                                    },
                                    scale.unwrap_or(1.0),
                                    reason.trim().to_string(),
                                )
                            } else {
                                (Vec::new(), 1.0, v)
                            }
                        }
                        _ => (Vec::new(), 1.0, v),
                    };
                    xfail_text_renderers = renderers;
                    xfail_text_scale = scale;
                    Some(reason)
                }
                None => None,
            }
        },
        xfail_text_renderers,
        xfail_text_scale,
        xfail_silhouette: source.find("//XFAIL_SILHOUETTE=").map(|p| {
            let rest = &source[p + "//XFAIL_SILHOUETTE=".len()..];
            let end = rest.find('\n').unwrap_or(rest.len());
            rest[..end].trim().to_string()
        }),
        text_dilate: source.find("//TEXT_DILATE=").map(|p| {
            let rest = &source[p + "//TEXT_DILATE=".len()..];
            rest.find(char::is_whitespace)
                .and_then(|end| rest[..end].parse().ok())
                .expect("Cannot parse //TEXT_DILATE=")
        }),
        trace_items: csv("//TRACE_ITEMS=")
            .into_iter()
            .map(|entry| {
                entry
                    .split_once(':')
                    .map(|(container, locals)| {
                        (
                            container.to_string(),
                            locals.split('+').map(str::to_string).collect::<Vec<_>>(),
                        )
                    })
                    .unwrap_or_else(|| panic!("Cannot parse //TRACE_ITEMS= entry '{entry}' (expected <container>:<child-id>)"))
            })
            .collect(),
        mask_inner,
        mask_decor,
        mask_shadow,
        phase_tol_ms: source.find("//PHASE_TOL_MS=").map_or(0, |p| {
            let rest = &source[p + "//PHASE_TOL_MS=".len()..];
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            rest[..end].parse().expect("Cannot parse //PHASE_TOL_MS=")
        }),
        tick_ms: source.find("//TICK_MS=").map_or(0, |p| {
            let rest = &source[p + "//TICK_MS=".len()..];
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            rest[..end].parse().expect("Cannot parse //TICK_MS=")
        }),
    }
}

#[test]
fn test_extract_parity() {
    let source = r"
//PARITY=motion
//TIMES=0,64,128,240
//TRACE_PROPS=progress
//TRACE_ELEMENTS=thumb,track
//ACTION=move: 12.5, 40
//ACTION=press:30,20
//DENSITIES=1,2
//PARITY_EPS=10
Blah {}
";
    let m = extract_parity(source);
    assert_eq!(m.parity.as_deref(), Some("motion"));
    assert_eq!(m.times, [0, 64, 128, 240]);
    assert_eq!(m.trace_props, ["progress"]);
    assert_eq!(m.trace_elements, ["thumb", "track"]);
    assert_eq!(
        m.actions,
        [
            ParityAction::Move { x: 12.5, y: 40.0, at_ms: 0 },
            ParityAction::Press { x: 30.0, y: 20.0, at_ms: 0 }
        ]
    );
    assert_eq!(m.densities, [1, 2]);
    assert_eq!(m.eps, Some(10.0));

    let neg = extract_parity("//PARITY=negative: wrong corner radius\nBlah {}");
    assert_eq!(neg.parity.as_deref(), Some("negative"));
    assert_eq!(neg.negative_note.as_deref(), Some("wrong corner radius"));
    assert_eq!(neg.densities, [1, 2]);
}

/// Extract `//ignore` comments from the source.
fn extract_ignores(source: &str) -> impl Iterator<Item = &'_ str> {
    static RX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"//ignore:\s*(.+)\s*\n").unwrap());
    RX.captures_iter(source).flat_map(|mat| {
        mat.get(1).unwrap().as_str().split(&[' ', ',']).map(str::trim).filter(|s| !s.is_empty())
    })
}

#[test]
fn test_extract_ignores() {
    assert!(extract_ignores("something").next().is_none());

    let source = r"
    //ignore: cpp
    //ignore: rust, nodejs
    Blah {}
";

    let r = extract_ignores(source).collect::<Vec<_>>();
    assert_eq!(r, ["cpp", "rust", "nodejs"]);
}

fn extract_edition(source: &str) -> Option<&str> {
    static RX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"//edition:\s*(\S+)\s*\n").unwrap());
    RX.captures(source).map(|mat| mat.get(1).unwrap().as_str())
}

/// The edition that `source` selects, or the one of this Slint release.
pub fn edition_or_current(source: &str) -> &str {
    extract_edition(source).unwrap_or(concat!(
        env!("CARGO_PKG_VERSION_MAJOR"),
        ".",
        env!("CARGO_PKG_VERSION_MINOR")
    ))
}

/// [`edition_or_current()`] as its major and minor version.
pub fn edition_version_or_current(source: &str) -> (u32, u32) {
    let edition = edition_or_current(source);
    edition
        .split_once('.')
        .and_then(|(major, minor)| Some((major.parse().ok()?, minor.parse().ok()?)))
        .unwrap_or_else(|| panic!("'{edition}' is not a Slint edition"))
}

/// Writes a `slint-project.json` into `directory` that compiles `main`
/// with the edition that `source` selects.
pub fn write_project_file(
    directory: &std::path::Path,
    main: &std::path::Path,
    source: &str,
) -> std::io::Result<()> {
    let contents = serde_json::json!({ "edition": edition_or_current(source), "main": main });
    std::fs::write(directory.join("slint-project.json"), contents.to_string())
}

#[test]
fn test_extract_edition() {
    assert!(extract_edition("something").is_none());
    assert_eq!(extract_edition("//edition: 1.18\nBlah {}\n"), Some("1.18"));
    assert_eq!(extract_edition("//edition: 1.18\r\nBlah {}\r\n"), Some("1.18"));
}

#[test]
fn test_edition_version_or_current() {
    assert_eq!(edition_version_or_current("//edition: 1.18\nBlah {}\n"), (1, 18));
    assert_eq!(
        edition_version_or_current("Blah {}\n"),
        (
            env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap(),
            env!("CARGO_PKG_VERSION_MINOR").parse().unwrap()
        )
    );
}

#[test]
#[should_panic(expected = "'1' is not a Slint edition")]
fn test_edition_version_or_current_rejects_a_malformed_edition() {
    edition_version_or_current("//edition: 1\n");
}

pub fn extract_cpp_namespace(source: &str) -> Option<String> {
    static RX: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"//cpp-namespace:\s*(.+)\s*\n").unwrap());
    RX.captures(source).map(|mat| mat.get(1).unwrap().as_str().trim().to_string())
}

#[test]
fn test_extract_cpp_namespace() {
    assert!(extract_cpp_namespace("something").is_none());

    let source = r"
    //cpp-namespace: ui
    Blah {}
";

    let r = extract_cpp_namespace(source);
    assert_eq!(r, Some("ui".to_string()));
}

#[test]
fn test_test_filter_matches() {
    assert!(test_filter_matches(None, "material/foo.slint"));
    assert!(test_filter_matches(Some(""), "material/foo.slint"));
    assert!(test_filter_matches(Some(" , "), "material/foo.slint"));
    assert!(test_filter_matches(Some("material"), "material/foo.slint"));
    assert!(test_filter_matches(Some("material/foo.slint"), "material/foo.slint"));
    assert!(!test_filter_matches(Some("material/foo.slint"), "material/foo_2.slint"));
    assert!(test_filter_matches(
        Some("material/bar.slint,material/foo.slint"),
        "material/foo.slint"
    ));
    assert!(!test_filter_matches(
        Some("material/bar.slint,material/baz.slint"),
        "material/foo.slint"
    ));
    // Windows-style separators in the relative path still match `/` filters.
    assert!(test_filter_matches(Some("material/foo.slint"), "material\\foo.slint"));
}
