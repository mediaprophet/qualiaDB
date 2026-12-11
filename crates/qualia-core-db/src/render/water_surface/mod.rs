//! Caller-buffered shoreline attributes for native open water meshes.
mod shoreline;
mod spatial;
pub use etalon_render::water_surface::{
    decode_flow_direction, decode_quality_and_regime, encode_flow_angle,
    encode_quality_and_regime, AquaConfigError, AquaQualityTier, AquaRegime, AquaSurfacePreset,
    WaterUniformPod, FLOW_ANGLE_BIAS,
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
