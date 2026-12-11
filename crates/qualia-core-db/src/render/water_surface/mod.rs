//! Caller-buffered shoreline attributes for native open water meshes.
mod shoreline;
mod spatial;
pub use etalon_render::water_surface::{
    decode_flow_direction, decode_quality_and_regime, encode_flow_angle,
    encode_quality_and_regime, evaluate_obstacle_hydrodynamics, fizeau_drag_coefficient,
    fizeau_shifted_wavelength_nm, maxwell_fresnel_stokes, quan_fry_water_ior, AquaConfigError,
    AquaDynamicsUniform, AquaEnvironmentUniform, AquaObstacle, AquaObstacleKind, AquaObstaclePod,
    AquaQualityTier, AquaRegime, AquaSurfacePreset, AquaWake, AquaWakeKind, AquaWakePod,
    EmfSpectrumBand, ObstacleFlowSample, WaterUniformPod, DEFAULT_HERO_WAVELENGTHS_NM,
    FLOW_ANGLE_BIAS, MAX_AQUA_OBSTACLES, MAX_AQUA_WAKES, SPEED_OF_LIGHT_M_S,
};
pub use shoreline::{
    shore_distance_into, shore_topology_into, ShoreError, ShoreReceipt, ShoreTopology,
};
pub use spatial::{shore_distance_accelerated_into, spatial_working_bytes, ShoreSpatialScratch};
pub const ALLOCATION_CLASS:crate::specialized_libs::computational_geometry::capability_manifests::AllocationClass=
    crate::specialized_libs::computational_geometry::capability_manifests::AllocationClass::HotZeroHeap;
/// The optional spatial builder delegates to the native bounded cold BVH
/// lifecycle; nearest-edge traversal itself stays allocation-free.
pub const SPATIAL_BUILD_ALLOCATION_CLASS:crate::specialized_libs::computational_geometry::capability_manifests::AllocationClass=
    crate::specialized_libs::computational_geometry::capability_manifests::AllocationClass::ColdBounded;
#[cfg(test)]
mod spatial_tests;
#[cfg(test)]
mod tests;
