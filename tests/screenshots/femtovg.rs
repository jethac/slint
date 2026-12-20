// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-4.0

//! Offscreen screenshot tests for FemtoVG's shared item renderer.
//!
//! They run with the other screenshot tests when the `femtovg` feature is enabled, and pass without
//! rendering on a machine without a WGPU adapter, unless `SLINT_TEST_REQUIRE_WGPU` is set.
//! `//PARITY=` cases also run their checks against the Compose references, see [`crate::parity`].

use i_slint_core::api::PhysicalSize;
use slint_interpreter::ComponentHandle;

/// The lowest `base_threshold` for a FemtoVG case.
///
/// GPU rasterizers round anti-aliasing and gradient interpolation differently: WARP and llvmpipe,
/// the software adapters on Windows and Linux CI, put channels up to 4 levels off references made
/// with Metal.
const MIN_BASE_THRESHOLD: f32 = 4.5;

pub struct TestCase {
    pub absolute_path: std::path::PathBuf,
    pub relative_path: std::path::PathBuf,
    pub reference_path: std::path::PathBuf,
    pub base_threshold: f32,
    pub size: PhysicalSize,
    pub scale_factor: f32,
    pub skip_warp: bool,
    pub skip_llvmpipe: bool,
}

pub fn run_test(testcase: TestCase) -> Result<(), Box<dyn std::error::Error>> {
    let Some(wgpu) = test_renderers::femtovg::init() else {
        return Ok(());
    };
    if (testcase.skip_warp && wgpu.is_warp) || (testcase.skip_llvmpipe && wgpu.is_llvmpipe) {
        return Ok(());
    }
    let source = std::fs::read_to_string(&testcase.absolute_path)?;
    let compiled = crate::interpreter::compile(&source, &testcase.absolute_path)?;
    let def = compiled.components().last().expect("There must be at least one exported component");
    let component = def.create()?;
    component.window().dispatch_event(i_slint_core::platform::WindowEvent::ScaleFactorChanged {
        scale_factor: testcase.scale_factor,
    });
    component.window().set_size(testcase.size);
    component.show()?;
    let screenshot = component.window().take_snapshot()?;
    let spec = test_driver_lib::extract_parity(&source);
    // `//PARITY=` cases have no FemtoVG golden of their own: the Compose references are their
    // ground truth. One is still compared when a case provides it.
    if spec.parity.is_none() || testcase.reference_path.exists() {
        crate::testing::compare_images(
            testcase.reference_path.to_str().unwrap(),
            &screenshot,
            Default::default(),
            &crate::testing::TestCaseOptions {
                base_threshold: testcase.base_threshold.max(MIN_BASE_THRESHOLD),
                ..Default::default()
            },
        )?;
    }
    if spec.parity.is_none() {
        return Ok(());
    }

    let (w, h) = crate::interpreter::case_size(&source).unwrap_or((64, 64));
    let rel = testcase.relative_path.with_extension("").to_string_lossy().replace('\\', "/");
    crate::parity::run_parity_case(
        "femtovg",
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
