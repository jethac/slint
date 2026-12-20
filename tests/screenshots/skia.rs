// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-4.0

use i_slint_core::api::PhysicalSize;
use slint_interpreter::ComponentHandle;

pub struct TestCase {
    pub absolute_path: std::path::PathBuf,
    pub relative_path: std::path::PathBuf,
    pub reference_path: std::path::PathBuf,
}

pub fn run_test(testcase: TestCase) -> Result<(), Box<dyn std::error::Error>> {
    test_renderers::skia::init();

    let source = std::fs::read_to_string(&testcase.absolute_path)?;
    let compiled = crate::interpreter::compile(&source, &testcase.absolute_path)?;

    let def = compiled.components().last().expect("There must be at least one exported component");
    let component = def.create().unwrap();
    if let Some((w, h)) = crate::interpreter::case_size(&source) {
        component
            .window()
            .set_size(i_slint_core::api::WindowSize::Physical(PhysicalSize::new(w, h)));
    }
    component.show().unwrap();

    let screenshot = component.window().take_snapshot().unwrap();

    // `//PARITY=` cases have no driver golden: the Compose references are
    // their ground truth, compared inside `run_parity`.
    if testcase.reference_path.exists() {
        // Images are rendered a bit differently on macOs.
        // Elsewhere the tolerance covers a last-bit difference of 2 per channel: tagging the raster
        // target as sRGB puts Skia on its color managed pipeline, whose float math rounds slightly
        // differently between the Linux and the Windows build even though every conversion is sRGB to
        // sRGB and therefore a no-op.
        let base_threshold = if cfg!(target_os = "macos") { 33. } else { 4. };

        crate::testing::compare_images(
            testcase.reference_path.to_str().unwrap(),
            &screenshot,
            Default::default(),
            &crate::testing::TestCaseOptions { base_threshold, ..Default::default() },
        )?;
    }

    run_parity(&testcase, &source, &def)
}

/// Runs the `//PARITY=` checks on the Skia renderer, re-instantiating the
/// component definition per density.
fn run_parity(
    testcase: &TestCase,
    source: &str,
    def: &slint_interpreter::ComponentDefinition,
) -> Result<(), Box<dyn std::error::Error>> {
    let spec = test_driver_lib::extract_parity(source);
    if spec.parity.is_none() {
        return Ok(());
    }
    let (w, h) = crate::interpreter::case_size(source).unwrap_or((64, 64));

    let rel = testcase.relative_path.with_extension("").to_string_lossy().replace('\\', "/");
    crate::parity::run_parity_case(
        "skia",
        &rel,
        &spec,
        &|component: &slint_interpreter::ComponentInstance, name: &str| {
            component.get_property(name).ok().map(crate::interpreter::trace_value)
        },
        |density| {
            let component = def.create().unwrap();
            component.window().dispatch_event(
                i_slint_core::platform::WindowEvent::ScaleFactorChanged {
                    scale_factor: density as f32,
                },
            );
            component.window().set_size(i_slint_core::api::WindowSize::Physical(
                PhysicalSize::new(w * density, h * density),
            ));
            component.show().unwrap();
            component
        },
        |component| component.window().take_snapshot().unwrap(),
    )
}
