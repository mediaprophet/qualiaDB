pub mod bioseal_lwe;
pub mod sface_embed_from_tensor;
pub mod template_hash;

pub use bioseal_lwe::{
    generate_bioseal, generate_bioseal_with_seed, reproduce_bioseal,
    reproduce_bioseal_from_helper, zeroize_f32_slice, BioSealCommitment, BioSealEnrollment,
    BioSealError, BioSealHelperData, RawTemplateExportForbidden, BIOSEAL_DEFAULT_NOISE_BOUND,
    BIOSEAL_FEATURE_DIM, BIOSEAL_LWE_N, BIOSEAL_LWE_Q, BIOSEAL_SECRET_BYTES,
};
pub use sface_embed_from_tensor::{sface_cosine, sface_embed_from_tensor, SFACE_EMBED_DIM};
pub use template_hash::{template_hash_from_roi, templates_match, BiometricTemplate};
