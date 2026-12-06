// Part of the cryptographic_library::key_management module (split per CLAUDE.md
// §11 — pure code motion, no behaviour change).
//
// Key quality assessment and generation descriptor types.
use crate::specialized_libs::cryptographic_library::*;

/// Generation algorithms
#[derive(Debug, Clone)]
pub struct GenerationAlgorithm {
    pub algorithm_id: String,
    pub algorithm: KeyAlgorithm,
    pub parameters: GenerationParameters,
    pub security_level: SecurityLevel,
}

/// Generation parameters
#[derive(Debug, Clone)]
pub struct GenerationParameters {
    pub key_size: usize,
    pub curve: Option<String>,
    pub hash_function: Option<String>,
    pub custom_params: HashMap<String, Vec<u8>>,
}

/// Entropy sources
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EntropySource {
    HardwareRNG,
    OSRandom,
    UserInput,
    Network,
    Quantum,
    Hybrid,
}

/// Key quality metrics
pub struct KeyQualityMetrics {
    pub entropy_score: f64,
    pub randomness_test_results: Vec<RandomnessTestResult>,
    pub security_assessment: SecurityAssessment,
}

/// Randomness test results
#[derive(Debug, Clone)]
pub struct RandomnessTestResult {
    pub test_name: String,
    pub test_type: RandomnessTestType,
    pub p_value: f64,
    pub passed: bool,
}

/// Randomness test types
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RandomnessTestType {
    Frequency,
    BlockFrequency,
    Runs,
    LongestRun,
    Serial,
    CUSUM,
    Custom(String),
}

/// Security assessment
#[derive(Debug, Clone)]
pub struct SecurityAssessment {
    pub vulnerability_score: f64,
    pub compliance_score: f64,
    pub recommendations: Vec<SecurityRecommendation>,
}

/// Security recommendations
#[derive(Debug, Clone)]
pub struct SecurityRecommendation {
    pub recommendation_id: String,
    pub severity: RecommendationSeverity,
    pub description: String,
    pub action_required: bool,
}

/// Recommendation severity
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RecommendationSeverity {
    Low,
    Medium,
    High,
    Critical,
}

impl GenerationAlgorithm {
    /// Creates a generation-algorithm descriptor for `algorithm`.
    pub fn new(algorithm: KeyAlgorithm) -> Self {
        Self {
            algorithm_id: format!("gen_{}", format!("{:?}", algorithm).to_lowercase()),
            algorithm,
            parameters: GenerationParameters {
                key_size: 256,
                curve: None,
                hash_function: None,
                custom_params: HashMap::new(),
            },
            security_level: SecurityLevel::High,
        }
    }
}

impl KeyQualityMetrics {
    /// Creates zeroed key-quality metrics.
    pub fn new() -> Self {
        Self {
            entropy_score: 0.0,
            randomness_test_results: Vec::new(),
            security_assessment: SecurityAssessment {
                vulnerability_score: 0.0,
                compliance_score: 1.0,
                recommendations: Vec::new(),
            },
        }
    }
}

impl SecurityAssessment {
    /// Creates a default security assessment.
    pub fn new() -> Self {
        Self {
            vulnerability_score: 0.0,
            compliance_score: 1.0,
            recommendations: Vec::new(),
        }
    }
}
