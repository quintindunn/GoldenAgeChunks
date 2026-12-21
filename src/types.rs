//! Public data structures returned by world generation and feature queries.

use crate::constants::CHUNK_SIZE;

/// A supported Minecraft world-generation version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MinecraftVersion {
    A104,
    A105,
    A106,
    A10601,
    A10603,
    A107,
    A10801,
    A109,
    A1010,
    A1011,
    A1012,
    A1013,
    A1015,
    A1017_02,
    A123,
    A126,
}

/// Selects the backend used for visual terrain fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TerrainBackend {
    /// Always use the authoritative f64 CPU implementation.
    Cpu,
    /// Use a hardware GPU when available, otherwise fall back to CPU.
    #[default]
    Auto,
    /// Request GPU terrain generation, with CPU fallback if initialization
    /// fails. This is useful for callers that want to report the fallback.
    Gpu,
}

impl MinecraftVersion {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::A104 => "a1.0.4",
            Self::A105 => "a1.0.5",
            Self::A106 => "a1.0.6",
            Self::A10601 => "a1.0.6_01",
            Self::A10603 => "a1.0.6_03",
            Self::A107 => "a1.0.7",
            Self::A10801 => "a1.0.8_01",
            Self::A109 => "a1.0.9",
            Self::A1010 => "a1.0.10",
            Self::A1011 => "a1.0.11",
            Self::A1012 => "a1.0.12",
            Self::A1013 => "a1.0.13",
            Self::A1015 => "a1.0.15",
            Self::A1017_02 => "a1.0.17_02",
            Self::A123 => "a1.2.3",
            Self::A126 => "a1.2.6",
        }
    }

    pub(crate) fn uses_a106_population(self) -> bool {
        matches!(
            self,
            Self::A106
                | Self::A10601
                | Self::A10603
                | Self::A107
                | Self::A10801
                | Self::A109
                | Self::A1010
                | Self::A1011
                | Self::A1012
                | Self::A1013
                | Self::A1015
                | Self::A1017_02
        )
    }

    pub(crate) fn uses_a1011_population(self) -> bool {
        matches!(
            self,
            Self::A1011
                | Self::A1012
                | Self::A1013
                | Self::A1015
                | Self::A1017_02
                | Self::A123
                | Self::A126
        )
    }

    pub(crate) fn uses_a123_biomes(self) -> bool {
        matches!(self, Self::A123 | Self::A126)
    }

    pub(crate) fn dungeon_attempts(self) -> u32 {
        match self {
            Self::A1015 | Self::A1017_02 | Self::A123 | Self::A126 => 8,
            _ => 4,
        }
    }
}

/// A single top-down map cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceCell {
    pub world_x: i32,
    pub world_z: i32,
    pub height: u8,
    pub block_id: u8,
}

/// The generated surface of one 16×16 chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkSurface {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub cells: Vec<SurfaceCell>,
}

/// The complete block array for one chunk.
///
/// Blocks use the same layout as the original alpha Java client:
/// `(local_x << 11) | (local_z << 7) | y`, with 32,768 bytes per chunk.
/// Keeping this available makes the generator useful to validators and
/// future features that need more than the topmost block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkBlocks {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub blocks: Vec<u8>,
}

/// A population feature layer that can be queried independently of the
/// rendered surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FeatureLayer {
    Ores,
    Trees,
    Vegetation,
    Dungeons,
    Monoliths,
    Liquids,
    Clay,
    Reeds,
    Pumpkins,
}

/// Optional work that can be enabled for feature queries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GenerationOptions {
    /// Evaluate Minecraft's light threshold when placing mushrooms.
    pub process_mushroom_light: bool,
}

impl FeatureLayer {
    pub const ALL: [Self; 9] = [
        Self::Ores,
        Self::Trees,
        Self::Vegetation,
        Self::Dungeons,
        Self::Monoliths,
        Self::Liquids,
        Self::Clay,
        Self::Reeds,
        Self::Pumpkins,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ores => "ores",
            Self::Trees => "trees",
            Self::Vegetation => "vegetation",
            Self::Dungeons => "dungeons",
            Self::Monoliths => "monoliths",
            Self::Liquids => "liquids",
            Self::Clay => "clay",
            Self::Reeds => "reeds",
            Self::Pumpkins => "pumpkins",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ores" => Some(Self::Ores),
            "trees" => Some(Self::Trees),
            "vegetation" => Some(Self::Vegetation),
            "dungeons" => Some(Self::Dungeons),
            "monoliths" => Some(Self::Monoliths),
            "liquids" => Some(Self::Liquids),
            "clay" => Some(Self::Clay),
            "reeds" => Some(Self::Reeds),
            "pumpkins" => Some(Self::Pumpkins),
            _ => None,
        }
    }

    /// Structure overlays must remain exact when the terrain view is sampled.
    /// Keep this classification centralized so future structure layers cannot
    /// accidentally inherit visual-only decimation.
    pub fn is_structure(self) -> bool {
        matches!(self, Self::Dungeons | Self::Monoliths)
    }
}

/// One world-space result returned by a feature query.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeaturePoint {
    pub layer: FeatureLayer,
    pub world_x: i32,
    pub world_y: u8,
    pub world_z: i32,
    pub block_id: u8,
}

/// Feature points found in a rectangular chunk range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureRegion {
    pub min_chunk_x: i32,
    pub min_chunk_z: i32,
    pub width_chunks: u32,
    pub depth_chunks: u32,
    pub points: Vec<FeaturePoint>,
}

impl FeatureRegion {
    pub fn width_blocks(&self) -> u32 {
        self.width_chunks * CHUNK_SIZE as u32
    }

    pub fn depth_blocks(&self) -> u32 {
        self.depth_chunks * CHUNK_SIZE as u32
    }

    pub fn to_json(&self) -> String {
        let mut output = String::with_capacity(self.points.len() * 55 + 100);
        output.push_str("{\"min_x\":");
        output.push_str(&self.min_chunk_x.to_string());
        output.push_str(",\"min_z\":");
        output.push_str(&self.min_chunk_z.to_string());
        output.push_str(",\"width\":");
        output.push_str(&self.width_blocks().to_string());
        output.push_str(",\"depth\":");
        output.push_str(&self.depth_blocks().to_string());
        output.push_str(",\"features\":[");

        for (index, point) in self.points.iter().enumerate() {
            if index != 0 {
                output.push(',');
            }
            output.push_str("{\"layer\":\"");
            output.push_str(point.layer.as_str());
            output.push_str("\",\"x\":");
            output.push_str(&point.world_x.to_string());
            output.push_str(",\"y\":");
            output.push_str(&point.world_y.to_string());
            output.push_str(",\"z\":");
            output.push_str(&point.world_z.to_string());
            output.push_str(",\"b\":");
            output.push_str(&point.block_id.to_string());
            output.push('}');
        }

        output.push_str("]}");
        output
    }
}

/// A rectangular chunk-range query result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceRegion {
    pub min_chunk_x: i32,
    pub min_chunk_z: i32,
    pub width_chunks: u32,
    pub depth_chunks: u32,
    pub cells: Vec<SurfaceCell>,
}

/// A top-down view sampled at a coarser block interval. The chunk rectangle
/// still describes the world-space bounds, while `sample_step` describes how
/// many world blocks each returned cell represents. This keeps the exact
/// `SurfaceRegion` API available for close zoom and code that needs every
/// block, without forcing the web viewer to request a million cells when a
/// few hundred thousand pixels are sufficient.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceView {
    pub min_chunk_x: i32,
    pub min_chunk_z: i32,
    pub width_chunks: u32,
    pub depth_chunks: u32,
    pub sample_step: u32,
    pub cells: Vec<SurfaceCell>,
}

impl SurfaceView {
    pub fn width_blocks(&self) -> u32 {
        self.width_chunks * CHUNK_SIZE as u32
    }

    pub fn depth_blocks(&self) -> u32 {
        self.depth_chunks * CHUNK_SIZE as u32
    }

    pub fn sample_width(&self) -> u32 {
        self.width_blocks().div_ceil(self.sample_step)
    }

    pub fn sample_depth(&self) -> u32 {
        self.depth_blocks().div_ceil(self.sample_step)
    }

    pub fn to_json_with_features(&self, features: &FeatureRegion) -> String {
        let packed = pack_surface_cells(&self.cells);
        let mut output = String::with_capacity(packed.len() + features.points.len() * 55 + 180);
        output.push_str("{\"min_x\":");
        output.push_str(&self.min_chunk_x.to_string());
        output.push_str(",\"min_z\":");
        output.push_str(&self.min_chunk_z.to_string());
        output.push_str(",\"width\":");
        output.push_str(&self.width_blocks().to_string());
        output.push_str(",\"depth\":");
        output.push_str(&self.depth_blocks().to_string());
        output.push_str(",\"sample_step\":");
        output.push_str(&self.sample_step.to_string());
        output.push_str(",\"sample_width\":");
        output.push_str(&self.sample_width().to_string());
        output.push_str(",\"sample_depth\":");
        output.push_str(&self.sample_depth().to_string());
        output.push_str(",\"cells_packed\":\"");
        output.push_str(&packed);
        output.push_str("\",\"features\":[");
        for (index, point) in features.points.iter().enumerate() {
            if index != 0 {
                output.push(',');
            }
            output.push_str("{\"layer\":\"");
            output.push_str(point.layer.as_str());
            output.push_str("\",\"x\":");
            output.push_str(&point.world_x.to_string());
            output.push_str(",\"y\":");
            output.push_str(&point.world_y.to_string());
            output.push_str(",\"z\":");
            output.push_str(&point.world_z.to_string());
            output.push_str(",\"b\":");
            output.push_str(&point.block_id.to_string());
            output.push('}');
        }
        output.push_str("]}");
        output
    }
}

impl SurfaceRegion {
    pub fn width_blocks(&self) -> u32 {
        self.width_chunks * CHUNK_SIZE as u32
    }

    pub fn depth_blocks(&self) -> u32 {
        self.depth_chunks * CHUNK_SIZE as u32
    }

    /// Serialize the region for the small local viewer without adding a
    /// dependency to the generation library.
    pub fn to_json(&self) -> String {
        let packed = pack_surface_cells(&self.cells);
        let mut output = String::with_capacity(packed.len() + 100);
        output.push_str("{\"min_x\":");
        output.push_str(&self.min_chunk_x.to_string());
        output.push_str(",\"min_z\":");
        output.push_str(&self.min_chunk_z.to_string());
        output.push_str(",\"width\":");
        output.push_str(&self.width_blocks().to_string());
        output.push_str(",\"depth\":");
        output.push_str(&self.depth_blocks().to_string());
        output.push_str(",\"cells_packed\":\"");
        output.push_str(&packed);
        output.push_str("\"}");
        output
    }

    pub fn to_json_with_features(&self, features: &FeatureRegion) -> String {
        self.to_json_with_features_packed(features, pack_surface_cells(&self.cells), false)
    }

    /// Serialize the region with rows ordered directly for browser rendering.
    /// The default API format remains chunk-major for compatibility; this
    /// variant avoids a full chunk-to-row remap in the web client.
    pub fn to_json_with_features_row_major(&self, features: &FeatureRegion) -> String {
        self.to_json_with_features_packed(
            features,
            pack_surface_cells_row_major(
                &self.cells,
                self.width_chunks as usize,
                self.depth_chunks as usize,
            ),
            true,
        )
    }

    fn to_json_with_features_packed(
        &self,
        features: &FeatureRegion,
        packed: String,
        row_major: bool,
    ) -> String {
        let mut output = String::with_capacity(packed.len() + features.points.len() * 55 + 130);
        output.push_str("{\"min_x\":");
        output.push_str(&self.min_chunk_x.to_string());
        output.push_str(",\"min_z\":");
        output.push_str(&self.min_chunk_z.to_string());
        output.push_str(",\"width\":");
        output.push_str(&self.width_blocks().to_string());
        output.push_str(",\"depth\":");
        output.push_str(&self.depth_blocks().to_string());
        if row_major {
            output.push_str(",\"cells_layout\":\"row-major\"");
        }
        output.push_str(",\"cells_packed\":\"");
        output.push_str(&packed);
        output.push_str("\",\"features\":[");
        for (index, point) in features.points.iter().enumerate() {
            if index != 0 {
                output.push(',');
            }
            output.push_str("{\"layer\":\"");
            output.push_str(point.layer.as_str());
            output.push_str("\",\"x\":");
            output.push_str(&point.world_x.to_string());
            output.push_str(",\"y\":");
            output.push_str(&point.world_y.to_string());
            output.push_str(",\"z\":");
            output.push_str(&point.world_z.to_string());
            output.push_str(",\"b\":");
            output.push_str(&point.block_id.to_string());
            output.push('}');
        }
        output.push_str("]}");
        output
    }
}

/// Pack the surface in the same chunk-major order used by region generation.
/// Each cell is two bytes: block ID followed by surface height. Base64 keeps
/// the response valid JSON while reducing the wire representation to roughly
/// one sixth of the old per-cell object format.
fn pack_surface_cells(cells: &[SurfaceCell]) -> String {
    let mut bytes = Vec::with_capacity(cells.len() * 2);
    for cell in cells {
        bytes.push(cell.block_id);
        bytes.push(cell.height);
    }
    base64_encode(&bytes)
}

fn pack_surface_cells_row_major(
    cells: &[SurfaceCell],
    width_chunks: usize,
    depth_chunks: usize,
) -> String {
    let width_blocks = width_chunks * CHUNK_SIZE;
    let depth_blocks = depth_chunks * CHUNK_SIZE;
    let mut bytes = vec![0u8; width_blocks * depth_blocks * 2];
    for chunk_z in 0..depth_chunks {
        for chunk_x in 0..width_chunks {
            let chunk_index = (chunk_z * width_chunks + chunk_x) * CHUNK_SIZE * CHUNK_SIZE;
            for local_z in 0..CHUNK_SIZE {
                for local_x in 0..CHUNK_SIZE {
                    let source = chunk_index + local_z * CHUNK_SIZE + local_x;
                    let row_index = (chunk_z * CHUNK_SIZE + local_z) * width_blocks
                        + chunk_x * CHUNK_SIZE
                        + local_x;
                    bytes[row_index * 2] = cells[source].block_id;
                    bytes[row_index * 2 + 1] = cells[source].height;
                }
            }
        }
    }
    base64_encode(&bytes)
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0] as usize;
        let second = chunk.get(1).copied().unwrap_or(0) as usize;
        let third = chunk.get(2).copied().unwrap_or(0) as usize;
        output.push(TABLE[first >> 2] as char);
        output.push(TABLE[((first & 0x03) << 4) | (second >> 4)] as char);
        output.push(if chunk.len() > 1 {
            TABLE[((second & 0x0f) << 2) | (third >> 6)] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            TABLE[third & 0x3f] as char
        } else {
            '='
        });
    }
    output
}
