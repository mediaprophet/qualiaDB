pub use etalon_wgsl_forge::numerical::ir::*;
pub mod q42_bridge;
pub use q42_bridge::{deserialize_graph, graph_merkle_root, opcode_of, serialize_graph};
