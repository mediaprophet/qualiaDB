// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Explicit `qrel:transducesWaveBetween` physical transducer DSP bridge.
//!
//! Strictly separates Maxwellian `.emf` electromagnetic wave state from
//! mechanical `.qac` acoustic pressure waves. Cross-domain energy conversion
//! only occurs through an explicitly validated physical transducer with
//! provenance metadata (`transducer_kind`, `emf_uri`, `qac_uri`, passband).

use core::fmt;

/// Canonical QualiaDB v1.9 predicate linking `.emf` and `.qac` wave streams via a transducer.
pub const PREDICATE_TRANSDUCES_WAVE_BETWEEN: &str = "qrel:transducesWaveBetween";

/// Physical wave domain tag enforcing strict separation between Maxwellian and mechanical waves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveDomain {
    /// Maxwellian electromagnetic wave state (`.emf`).
    EmfMaxwellian,
    /// Mechanical acoustic pressure wave state (`.qac`).
    QacMechanical,
}

/// Direction of physical transduction across a `qrel:transducesWaveBetween` bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransductionDirection {
    /// Electromagnetic (`.emf`) -> Mechanical acoustic pressure (`.qac`).
    EmfToQac,
    /// Mechanical acoustic pressure (`.qac`) -> Electromagnetic (`.emf`).
    QacToEmf,
}

/// Physical transducer mechanism authorized to couple `.emf` and `.qac` domains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransducerKind {
    /// Dynamic / moving-coil transducer (Faraday induction, bidirectional).
    ElectromagneticCoilMic,
    /// Piezoelectric crystal / ceramic transducer (direct & converse piezo effect, bidirectional).
    PiezoelectricTransducer,
    /// RF carrier envelope / AM audio demodulator (unidirectional `.emf` -> `.qac`).
    RfAudioDemodulator,
    /// Modulated optical/laser thermoelastic photoacoustic discharge (unidirectional `.emf` -> `.qac`).
    PhotoacousticDischarge,
}

impl TransducerKind {
    /// Returns whether this physical mechanism supports the requested transduction direction.
    #[inline]
    pub const fn supports_direction(self, direction: TransductionDirection) -> bool {
        match (self, direction) {
            (Self::ElectromagneticCoilMic | Self::PiezoelectricTransducer, _) => true,
            (
                Self::RfAudioDemodulator | Self::PhotoacousticDischarge,
                TransductionDirection::EmfToQac,
            ) => true,
            (
                Self::RfAudioDemodulator | Self::PhotoacousticDischarge,
                TransductionDirection::QacToEmf,
            ) => false,
        }
    }
}

/// Maxwellian `.emf` wave sample (strictly distinct from `.qac` mechanical pressure).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmfWaveSample {
    /// Electric field amplitude in V/m.
    pub field_v_per_m: f32,
    /// Carrier or modulation frequency in Hz (`> 0`).
    pub carrier_freq_hz: f32,
    /// Incident optical or RF power flux density in W/m^2 (`>= 0`).
    pub power_flux_w_m2: f32,
}

/// Mechanical `.qac` acoustic pressure sample (strictly distinct from `.emf`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QacPressureSample {
    /// Acoustic pressure deviation in Pascals (Pa).
    pub pressure_pa: f32,
    /// Mechanical acoustic frequency in Hz (`> 0`).
    pub acoustic_freq_hz: f32,
}

/// Provenance metadata binding a `qrel:transducesWaveBetween` physical bridge.
#[derive(Clone, Debug, PartialEq)]
pub struct TransducerProvenance {
    pub predicate_iri: &'static str,
    pub transducer_kind: TransducerKind,
    pub emf_uri: String,
    pub qac_uri: String,
    pub min_freq_hz: f32,
    pub max_freq_hz: f32,
    /// Linear physical transduction sensitivity (`> 0`).
    pub coupling_sensitivity: f32,
}

impl TransducerProvenance {
    /// Constructs and fail-closed validates transducer provenance metadata.
    pub fn new(
        transducer_kind: TransducerKind,
        emf_uri: impl Into<String>,
        qac_uri: impl Into<String>,
        min_freq_hz: f32,
        max_freq_hz: f32,
        coupling_sensitivity: f32,
    ) -> Result<Self, TransducerError> {
        let prov = Self {
            predicate_iri: PREDICATE_TRANSDUCES_WAVE_BETWEEN,
            transducer_kind,
            emf_uri: emf_uri.into(),
            qac_uri: qac_uri.into(),
            min_freq_hz,
            max_freq_hz,
            coupling_sensitivity,
        };
        prov.validate()?;
        Ok(prov)
    }

    /// Fail-closed validation of URIs, domain separation, passband, and sensitivity.
    pub fn validate(&self) -> Result<(), TransducerError> {
        if self.predicate_iri != PREDICATE_TRANSDUCES_WAVE_BETWEEN {
            return Err(TransducerError::InvalidProvenance("predicate_iri"));
        }
        if self.emf_uri.trim().is_empty() {
            return Err(TransducerError::InvalidProvenance("emf_uri"));
        }
        if self.qac_uri.trim().is_empty() {
            return Err(TransducerError::InvalidProvenance("qac_uri"));
        }
        if self.emf_uri == self.qac_uri {
            return Err(TransducerError::DomainConflationDetected);
        }
        if !self.min_freq_hz.is_finite()
            || !self.max_freq_hz.is_finite()
            || self.min_freq_hz <= 0.0
            || self.max_freq_hz <= self.min_freq_hz
        {
            return Err(TransducerError::InvalidProvenance("frequency_band_hz"));
        }
        if !self.coupling_sensitivity.is_finite() || self.coupling_sensitivity <= 0.0 {
            return Err(TransducerError::InvalidProvenance("coupling_sensitivity"));
        }
        Ok(())
    }

    #[inline]
    pub fn admits_frequency(&self, freq_hz: f32) -> bool {
        freq_hz.is_finite() && freq_hz >= self.min_freq_hz && freq_hz <= self.max_freq_hz
    }
}

/// Fail-closed errors for `.emf` <-> `.qac` physical transduction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransducerError {
    InvalidProvenance(&'static str),
    DomainConflationDetected,
    UnsupportedDirection {
        kind: TransducerKind,
        direction: TransductionDirection,
    },
    FrequencyOutOfBand {
        freq_hz: f32,
        min_freq_hz: f32,
        max_freq_hz: f32,
    },
    InvalidSampleRate,
    NonFiniteSignal(&'static str),
    BufferLengthMismatch,
}

impl fmt::Display for TransducerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProvenance(field) => write!(f, "invalid transducer provenance: {field}"),
            Self::DomainConflationDetected => {
                write!(f, "emf_uri and qac_uri must remain strictly distinct domains")
            }
            Self::UnsupportedDirection { kind, direction } => {
                write!(f, "transducer {kind:?} does not support {direction:?}")
            }
            Self::FrequencyOutOfBand {
                freq_hz,
                min_freq_hz,
                max_freq_hz,
            } => write!(
                f,
                "frequency {freq_hz} Hz outside transducer passband [{min_freq_hz}, {max_freq_hz}] Hz"
            ),
            Self::InvalidSampleRate => write!(f, "sample rate must be finite and > 0 Hz"),
            Self::NonFiniteSignal(field) => write!(f, "non-finite signal in {field}"),
            Self::BufferLengthMismatch => write!(f, "input and output slices must have equal length"),
        }
    }
}

impl std::error::Error for TransducerError {}

/// Execution receipt proving explicit `qrel:transducesWaveBetween` domain separation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransductionReceipt {
    pub predicate_iri: &'static str,
    pub transducer_kind: TransducerKind,
    pub direction: TransductionDirection,
    pub source_domain: WaveDomain,
    pub target_domain: WaveDomain,
    pub samples_processed: usize,
    pub peak_output: f32,
}

/// Stateful, zero-heap-in-processing `.emf` <-> `.qac` physical transducer DSP bridge.
#[derive(Clone, Debug)]
pub struct TransducerBridge {
    provenance: TransducerProvenance,
    envelope_state: f32,
    dc_blocker_x1: f32,
    dc_blocker_y1: f32,
    thermal_pressure_state: f32,
}

impl TransducerBridge {
    /// Creates a validated transducer bridge.
    pub fn new(provenance: TransducerProvenance) -> Result<Self, TransducerError> {
        provenance.validate()?;
        Ok(Self {
            provenance,
            envelope_state: 0.0,
            dc_blocker_x1: 0.0,
            dc_blocker_y1: 0.0,
            thermal_pressure_state: 0.0,
        })
    }

    #[inline]
    pub fn provenance(&self) -> &TransducerProvenance {
        &self.provenance
    }

    /// Transduces Maxwellian `.emf` wave samples into mechanical `.qac` pressure samples.
    pub fn transduce_emf_to_qac(
        &mut self,
        emf_in: &[EmfWaveSample],
        qac_out: &mut [QacPressureSample],
        sample_rate_hz: f32,
    ) -> Result<TransductionReceipt, TransducerError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(TransducerError::InvalidSampleRate);
        }
        if emf_in.len() != qac_out.len() {
            return Err(TransducerError::BufferLengthMismatch);
        }
        let kind = self.provenance.transducer_kind;
        if !kind.supports_direction(TransductionDirection::EmfToQac) {
            return Err(TransducerError::UnsupportedDirection {
                kind,
                direction: TransductionDirection::EmfToQac,
            });
        }

        let sens = self.provenance.coupling_sensitivity;
        let env_alpha = (-1.0 / (0.002 * sample_rate_hz)).exp();
        let thermal_alpha = (-1.0 / (0.0015 * sample_rate_hz)).exp();
        let mut peak_output = 0.0f32;

        for (src, dst) in emf_in.iter().zip(qac_out.iter_mut()) {
            if !src.field_v_per_m.is_finite() || !src.power_flux_w_m2.is_finite() {
                return Err(TransducerError::NonFiniteSignal("EmfWaveSample"));
            }
            if src.power_flux_w_m2 < 0.0 {
                return Err(TransducerError::NonFiniteSignal("power_flux_w_m2"));
            }
            if !self.provenance.admits_frequency(src.carrier_freq_hz) {
                return Err(TransducerError::FrequencyOutOfBand {
                    freq_hz: src.carrier_freq_hz,
                    min_freq_hz: self.provenance.min_freq_hz,
                    max_freq_hz: self.provenance.max_freq_hz,
                });
            }

            let (pressure_pa, acoustic_freq_hz) = match kind {
                TransducerKind::ElectromagneticCoilMic => {
                    // Converse Lorentz force motor: F = B * L * I -> pressure proportional to field.
                    (src.field_v_per_m * sens, src.carrier_freq_hz)
                }
                TransducerKind::PiezoelectricTransducer => {
                    // Converse piezoelectric effect: mechanical stress proportional to E-field.
                    (src.field_v_per_m * sens, src.carrier_freq_hz)
                }
                TransducerKind::RfAudioDemodulator => {
                    // Envelope detector + DC blocker recovers baseband mechanical audio from RF carrier.
                    let rect = src.field_v_per_m.abs();
                    self.envelope_state = env_alpha * self.envelope_state + (1.0 - env_alpha) * rect;
                    let dc_blocked =
                        self.envelope_state - self.dc_blocker_x1 + 0.995 * self.dc_blocker_y1;
                    self.dc_blocker_x1 = self.envelope_state;
                    self.dc_blocker_y1 = dc_blocked;
                    let baseband_hz = (src.carrier_freq_hz * 0.001).clamp(20.0, 20_000.0);
                    (dc_blocked * sens, baseband_hz)
                }
                TransducerKind::PhotoacousticDischarge => {
                    // Thermoelastic expansion driven by dP_optical/dt (modulated optical flux).
                    let prev = self.thermal_pressure_state;
                    self.thermal_pressure_state =
                        thermal_alpha * prev + (1.0 - thermal_alpha) * src.power_flux_w_m2;
                    let dp = src.power_flux_w_m2 - prev;
                    (dp * sens, src.carrier_freq_hz.clamp(20.0, 200_000.0))
                }
            };

            *dst = QacPressureSample {
                pressure_pa,
                acoustic_freq_hz,
            };
            peak_output = peak_output.max(pressure_pa.abs());
        }

        Ok(TransductionReceipt {
            predicate_iri: self.provenance.predicate_iri,
            transducer_kind: kind,
            direction: TransductionDirection::EmfToQac,
            source_domain: WaveDomain::EmfMaxwellian,
            target_domain: WaveDomain::QacMechanical,
            samples_processed: emf_in.len(),
            peak_output,
        })
    }

    /// Transduces mechanical `.qac` pressure samples into Maxwellian `.emf` wave samples.
    pub fn transduce_qac_to_emf(
        &mut self,
        qac_in: &[QacPressureSample],
        emf_out: &mut [EmfWaveSample],
    ) -> Result<TransductionReceipt, TransducerError> {
        if qac_in.len() != emf_out.len() {
            return Err(TransducerError::BufferLengthMismatch);
        }
        let kind = self.provenance.transducer_kind;
        if !kind.supports_direction(TransductionDirection::QacToEmf) {
            return Err(TransducerError::UnsupportedDirection {
                kind,
                direction: TransductionDirection::QacToEmf,
            });
        }

        let sens = self.provenance.coupling_sensitivity;
        let mut peak_output = 0.0f32;

        for (src, dst) in qac_in.iter().zip(emf_out.iter_mut()) {
            if !src.pressure_pa.is_finite() {
                return Err(TransducerError::NonFiniteSignal("QacPressureSample"));
            }
            if !self.provenance.admits_frequency(src.acoustic_freq_hz) {
                return Err(TransducerError::FrequencyOutOfBand {
                    freq_hz: src.acoustic_freq_hz,
                    min_freq_hz: self.provenance.min_freq_hz,
                    max_freq_hz: self.provenance.max_freq_hz,
                });
            }

            let field_v_per_m = src.pressure_pa * sens;
            // Free-space Poynting magnitude proxy S = E^2 / Z_0 (Z_0 ~ 376.73 ohms).
            let power_flux_w_m2 = (field_v_per_m * field_v_per_m) / 376.730_32;

            *dst = EmfWaveSample {
                field_v_per_m,
                carrier_freq_hz: src.acoustic_freq_hz,
                power_flux_w_m2,
            };
            peak_output = peak_output.max(field_v_per_m.abs());
        }

        Ok(TransductionReceipt {
            predicate_iri: self.provenance.predicate_iri,
            transducer_kind: kind,
            direction: TransductionDirection::QacToEmf,
            source_domain: WaveDomain::QacMechanical,
            target_domain: WaveDomain::EmfMaxwellian,
            samples_processed: qac_in.len(),
            peak_output,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provenance_rejects_domain_conflation_and_invalid_passbands() {
        let same_uri = TransducerProvenance::new(
            TransducerKind::ElectromagneticCoilMic,
            "qualia://stream/shared",
            "qualia://stream/shared",
            20.0,
            20_000.0,
            0.05,
        );
        assert_eq!(same_uri, Err(TransducerError::DomainConflationDetected));

        let inverted_band = TransducerProvenance::new(
            TransducerKind::PiezoelectricTransducer,
            "qualia://emf/piezo-1",
            "qualia://qac/piezo-1",
            40_000.0,
            20_000.0,
            0.1,
        );
        assert!(inverted_band.is_err());

        let zero_freq = TransducerProvenance::new(
            TransducerKind::PiezoelectricTransducer,
            "qualia://emf/piezo-1",
            "qualia://qac/piezo-1",
            0.0,
            20_000.0,
            0.1,
        );
        assert!(zero_freq.is_err());
    }

    #[test]
    fn bidirectional_coil_and_piezo_preserve_strict_domain_separation() {
        let prov = TransducerProvenance::new(
            TransducerKind::ElectromagneticCoilMic,
            "qualia://emf/coil-mic-01",
            "qualia://qac/coil-mic-01",
            20.0,
            20_000.0,
            0.02,
        )
        .expect("valid coil provenance");
        let mut bridge = TransducerBridge::new(prov).expect("bridge");

        let qac_in = [
            QacPressureSample {
                pressure_pa: 0.5,
                acoustic_freq_hz: 440.0,
            },
            QacPressureSample {
                pressure_pa: -0.5,
                acoustic_freq_hz: 440.0,
            },
        ];
        let mut emf_out = [EmfWaveSample::default(); 2];
        let receipt = bridge
            .transduce_qac_to_emf(&qac_in, &mut emf_out)
            .expect("qac->emf");
        assert_eq!(receipt.predicate_iri, PREDICATE_TRANSDUCES_WAVE_BETWEEN);
        assert_eq!(receipt.source_domain, WaveDomain::QacMechanical);
        assert_eq!(receipt.target_domain, WaveDomain::EmfMaxwellian);
        assert!((emf_out[0].field_v_per_m - 0.01).abs() < 1.0e-6);

        let mut qac_back = [QacPressureSample::default(); 2];
        let rev_receipt = bridge
            .transduce_emf_to_qac(&emf_out, &mut qac_back, 48_000.0)
            .expect("emf->qac");
        assert_eq!(rev_receipt.source_domain, WaveDomain::EmfMaxwellian);
        assert_eq!(rev_receipt.target_domain, WaveDomain::QacMechanical);
        assert!(qac_back[0].pressure_pa > 0.0);
    }

    #[test]
    fn unidirectional_rf_and_photoacoustic_reject_reverse_and_out_of_band() {
        let rf_prov = TransducerProvenance::new(
            TransducerKind::RfAudioDemodulator,
            "qualia://emf/am-band-01",
            "qualia://qac/am-audio-01",
            530_000.0,
            1_700_000.0,
            0.5,
        )
        .expect("rf provenance");
        let mut rf_bridge = TransducerBridge::new(rf_prov).expect("rf bridge");

        let qac_in = [QacPressureSample {
            pressure_pa: 0.2,
            acoustic_freq_hz: 1_000.0,
        }];
        let mut emf_out = [EmfWaveSample::default(); 1];
        assert!(matches!(
            rf_bridge.transduce_qac_to_emf(&qac_in, &mut emf_out),
            Err(TransducerError::UnsupportedDirection { .. })
        ));

        // Out-of-band carrier frequency is rejected fail-closed.
        let bad_emf = [EmfWaveSample {
            field_v_per_m: 1.0,
            carrier_freq_hz: 1_000.0,
            power_flux_w_m2: 0.01,
        }];
        let mut qac_out = [QacPressureSample::default(); 1];
        assert!(matches!(
            rf_bridge.transduce_emf_to_qac(&bad_emf, &mut qac_out, 48_000.0),
            Err(TransducerError::FrequencyOutOfBand { .. })
        ));

        // Photoacoustic discharge converts modulated optical power flux into acoustic pressure.
        let pa_prov = TransducerProvenance::new(
            TransducerKind::PhotoacousticDischarge,
            "qualia://emf/laser-pulse-01",
            "qualia://qac/photoacoustic-01",
            100.0,
            100_000.0,
            0.005,
        )
        .expect("pa provenance");
        let mut pa_bridge = TransducerBridge::new(pa_prov).expect("pa bridge");
        let laser_pulse = [
            EmfWaveSample {
                field_v_per_m: 0.0,
                carrier_freq_hz: 4_000.0,
                power_flux_w_m2: 0.0,
            },
            EmfWaveSample {
                field_v_per_m: 0.0,
                carrier_freq_hz: 4_000.0,
                power_flux_w_m2: 200.0,
            },
        ];
        let mut pa_qac = [QacPressureSample::default(); 2];
        let pa_receipt = pa_bridge
            .transduce_emf_to_qac(&laser_pulse, &mut pa_qac, 48_000.0)
            .expect("photoacoustic");
        assert!(pa_receipt.peak_output > 0.5);
        assert!(pa_qac[1].pressure_pa > pa_qac[0].pressure_pa);
    }
}
