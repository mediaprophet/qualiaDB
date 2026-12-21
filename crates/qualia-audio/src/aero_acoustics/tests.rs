// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use super::*;
use core::f32::consts::PI;

fn spectral_centroid_hz(samples: &[f32], sample_rate_hz: f32) -> f32 {
    let n = samples.len();
    let half = n / 2;
    let mut num = 0.0f64;
    let mut den = 0.0f64;
    for k in 1..=half {
        let freq = (k as f64) * f64::from(sample_rate_hz) / (n as f64);
        let mut re = 0.0f64;
        let mut im = 0.0f64;
        let step = 2.0 * f64::from(PI) * (k as f64) / (n as f64);
        for (i, &s) in samples.iter().enumerate() {
            let angle = step * (i as f64);
            let sf = f64::from(s);
            re += sf * angle.cos();
            im -= sf * angle.sin();
        }
        let mag = (re * re + im * im).sqrt();
        num += freq * mag;
        den += mag;
    }
    if den <= 1.0e-12 {
        0.0
    } else {
        (num / den) as f32
    }
}

#[test]
fn calm_air_produces_near_silence_with_no_static_wind_loop() {
    let sr = 48_000.0;
    let mut synth = FlutterQacSynthesizer::new(sr, 42).expect("synth init");
    let calm = CohortFlutterFrame::default();
    let mut buf = [0.0f32; 512];

    let stats = synth.render_block(&calm, &mut buf).expect("calm render");
    assert_eq!(stats.rms, 0.0);
    assert_eq!(stats.peak, 0.0);
    assert!(buf.iter().all(|&s| s == 0.0));

    // After a gust, returning to calm air decays cleanly to near-silence.
    let gust = CohortFlutterFrame {
        cohort_energy_j: [0.02; FLUTTER_ENERGY_COHORT_SLOTS],
        wind_speed_m_s: 8.0,
        ..CohortFlutterFrame::default()
    };
    let gust_stats = synth.render_block(&gust, &mut buf).expect("gust render");
    assert!(gust_stats.rms > 0.01);

    let mut settle_stats = FlutterBlockStats::default();
    for _ in 0..16 {
        settle_stats = synth.render_block(&calm, &mut buf).expect("settle render");
    }
    assert!(
        settle_stats.rms < 1.0e-4,
        "calm air should decay to near-silence, got rms={}",
        settle_stats.rms
    );
}

#[test]
fn higher_wind_and_flutter_energy_monotonically_increases_rustle_rms() {
    let sr = 48_000.0;
    let tiers = [
        (0.0f32, 0.0f32),
        (1.5f32, 0.0005f32),
        (4.5f32, 0.005f32),
        (9.0f32, 0.03f32),
    ];
    let mut prev_rms = -1.0f32;
    for &(wind, slot_j) in &tiers {
        let mut synth = FlutterQacSynthesizer::new(sr, 1337).expect("synth init");
        let frame = CohortFlutterFrame {
            cohort_energy_j: [slot_j; FLUTTER_ENERGY_COHORT_SLOTS],
            wind_speed_m_s: wind,
            moisture_turgor_ratio: 0.4,
            ..CohortFlutterFrame::default()
        };
        let mut buf = [0.0f32; 1024];
        let stats = synth.render_block(&frame, &mut buf).expect("render");
        assert!(
            stats.rms > prev_rms,
            "expected monotonic RMS increase at wind={wind}, got {} <= {}",
            stats.rms,
            prev_rms
        );
        prev_rms = stats.rms;
    }
}

#[test]
fn dry_foliage_shifts_spectral_energy_higher_than_turgid_foliage() {
    let sr = 48_000.0;
    let mut dry_synth = FlutterQacSynthesizer::new(sr, 777).expect("dry synth");
    let mut turgid_synth = FlutterQacSynthesizer::new(sr, 777).expect("turgid synth");

    let base = CohortFlutterFrame {
        cohort_energy_j: [0.004; FLUTTER_ENERGY_COHORT_SLOTS],
        wind_speed_m_s: 5.0,
        ..CohortFlutterFrame::default()
    };
    let dry_frame = CohortFlutterFrame {
        moisture_turgor_ratio: 0.08,
        ..base
    };
    let turgid_frame = CohortFlutterFrame {
        moisture_turgor_ratio: 0.92,
        ..base
    };

    let mut dry_buf = [0.0f32; 512];
    let mut turgid_buf = [0.0f32; 512];
    // Warm up filter states over one block, then measure the second block.
    dry_synth.render_block(&dry_frame, &mut dry_buf).expect("dry warm");
    turgid_synth
        .render_block(&turgid_frame, &mut turgid_buf)
        .expect("turgid warm");
    let dry_stats = dry_synth.render_block(&dry_frame, &mut dry_buf).expect("dry");
    let turgid_stats = turgid_synth
        .render_block(&turgid_frame, &mut turgid_buf)
        .expect("turgid");

    assert!(dry_stats.rustle_center_hz > turgid_stats.rustle_center_hz + 2_000.0);
    let dry_centroid = spectral_centroid_hz(&dry_buf, sr);
    let turgid_centroid = spectral_centroid_hz(&turgid_buf, sr);
    assert!(
        dry_centroid > turgid_centroid + 800.0,
        "dry foliage spectral centroid ({dry_centroid} Hz) should exceed turgid ({turgid_centroid} Hz)"
    );
}

#[test]
fn serene_peak_limiter_caps_extreme_transients_cleanly() {
    let sr = 48_000.0;
    let ceiling = 0.5;
    let mut limiter = SerenePeakLimiter::new(sr, ceiling).expect("limiter");
    for &spike in &[10.0f32, -25.0, 100.0, -0.9, 0.2] {
        let (y, _active) = limiter.process_sample(spike);
        assert!(y.is_finite());
        assert!(
            y.abs() <= ceiling + 1.0e-6,
            "limiter exceeded ceiling {ceiling} with {y}"
        );
    }

    let mut synth = FlutterQacSynthesizer::new(sr, 99)
        .expect("synth")
        .with_serene_ceiling(ceiling)
        .expect("ceiling");
    let storm = CohortFlutterFrame {
        cohort_energy_j: [5.0; FLUTTER_ENERGY_COHORT_SLOTS],
        wind_speed_m_s: 32.0,
        moisture_turgor_ratio: 0.05,
        ..CohortFlutterFrame::default()
    };
    let mut buf = [0.0f32; 1024];
    let stats = synth.render_block(&storm, &mut buf).expect("storm render");
    assert!(stats.limiter_active);
    assert!(stats.peak <= ceiling + 1.0e-6);
    assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= ceiling + 1.0e-6));
}

#[test]
fn aeolian_strouhal_law_and_determinism_hold() {
    let f_s = aeolian_strouhal_hz(10.0, 0.01);
    assert!((f_s - 200.0).abs() < 1.0e-4);

    let uj = [500_000u32; FLUTTER_ENERGY_COHORT_SLOTS];
    let frame = CohortFlutterFrame::from_readback_uj(&uj, 6.0, 0.01, 0.03, 0.35, 0.03, 1600.0);
    assert!((frame.total_energy_j() - 8.0).abs() < 1.0e-4);

    let mut s1 = FlutterQacSynthesizer::new(48_000.0, 2026).expect("s1");
    let mut s2 = FlutterQacSynthesizer::new(48_000.0, 2026).expect("s2");
    let mut b1 = [0.0f32; 256];
    let mut b2 = [0.0f32; 256];
    let st1 = s1.render_block(&frame, &mut b1).expect("b1");
    let st2 = s2.render_block(&frame, &mut b2).expect("b2");
    assert_eq!(b1, b2);
    assert_eq!(st1, st2);
    assert!((st1.aeolian_freq_hz - aeolian_strouhal_hz(6.0, 0.02)).abs() < 1.0e-3);
}

#[test]
fn fail_closed_validation_rejects_invalid_frames() {
    let mut synth = FlutterQacSynthesizer::new(48_000.0, 1).expect("synth");
    let mut buf = [0.0f32; 64];

    let bad_wind = CohortFlutterFrame {
        wind_speed_m_s: -1.0,
        ..CohortFlutterFrame::default()
    };
    assert!(synth.render_block(&bad_wind, &mut buf).is_err());

    let bad_moisture = CohortFlutterFrame {
        moisture_turgor_ratio: 1.5,
        ..CohortFlutterFrame::default()
    };
    assert!(synth.render_block(&bad_moisture, &mut buf).is_err());

    let mut bad_energy = CohortFlutterFrame::default();
    bad_energy.cohort_energy_j[3] = f32::NAN;
    assert!(synth.render_block(&bad_energy, &mut buf).is_err());
}

#[test]
fn wind_refraction_separates_downwind_upwind_doppler_and_wavebands() {
    assert_eq!(classify_acoustic_waveband(8.0).expect("infra"), AcousticWaveband::Infrasound);
    assert_eq!(classify_acoustic_waveband(1_000.0).expect("audible"), AcousticWaveband::Audible);
    assert_eq!(classify_acoustic_waveband(45_000.0).expect("ultra"), AcousticWaveband::Ultrasound);
    assert!(classify_acoustic_waveband(0.0).is_err());
    assert!(classify_acoustic_waveband(-5.0).is_err());

    let profile = AtmosphericAcousticProfile {
        ambient_temp_k: 293.15,
        relative_humidity: 0.45,
        wind_vector_m_s: [8.0, 0.0, 0.0],
        wind_shear_s_inv: 0.12,
        temp_lapse_k_per_m: -0.0065,
    };

    // Downwind: listener at +X relative to source.
    let downwind = evaluate_wind_refraction(
        &profile,
        [0.0, 2.0, 0.0],
        [150.0, 2.0, 0.0],
        [0.0; 3],
        [0.0; 3],
        1_000.0,
    )
    .expect("downwind");
    // Upwind: listener at -X relative to source.
    let upwind = evaluate_wind_refraction(
        &profile,
        [0.0, 2.0, 0.0],
        [-150.0, 2.0, 0.0],
        [0.0; 3],
        [0.0; 3],
        1_000.0,
    )
    .expect("upwind");

    assert!(downwind.downward_refraction);
    assert!(!upwind.downward_refraction);
    assert!(downwind.refraction_attenuation_db < upwind.refraction_attenuation_db);
    assert!(downwind.total_gain_linear > upwind.total_gain_linear);

    // Doppler shift: source moving toward listener raises observed frequency.
    let approaching = evaluate_wind_refraction(
        &profile,
        [0.0, 2.0, 0.0],
        [100.0, 2.0, 0.0],
        [15.0, 0.0, 0.0],
        [0.0; 3],
        1_000.0,
    )
    .expect("approaching");
    let receding = evaluate_wind_refraction(
        &profile,
        [0.0, 2.0, 0.0],
        [100.0, 2.0, 0.0],
        [-15.0, 0.0, 0.0],
        [0.0; 3],
        1_000.0,
    )
    .expect("receding");
    assert!(approaching.observed_freq_hz > 1_000.0);
    assert!(receding.observed_freq_hz < 1_000.0);

    // Atmospheric absorption increases monotonically from infrasound -> audible -> ultrasound.
    let infra = evaluate_wind_refraction(&profile, [0.0; 3], [50.0, 0.0, 0.0], [0.0; 3], [0.0; 3], 10.0)
        .expect("infra");
    let aud = evaluate_wind_refraction(&profile, [0.0; 3], [50.0, 0.0, 0.0], [0.0; 3], [0.0; 3], 2_000.0)
        .expect("aud");
    let ultra = evaluate_wind_refraction(&profile, [0.0; 3], [50.0, 0.0, 0.0], [0.0; 3], [0.0; 3], 40_000.0)
        .expect("ultra");
    assert!(ultra.atmospheric_absorption_db > aud.atmospheric_absorption_db);
    assert!(aud.atmospheric_absorption_db > infra.atmospheric_absorption_db);
}
