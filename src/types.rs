//! Public data structures returned by world generation and feature queries.

use crate::constants::CHUNK_SIZE;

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
    Liquids,
}

impl FeatureLayer {
    pub const ALL: [Self; 5] = [
        Self::Ores,
        Self::Trees,
        Self::Vegetation,
        Self::Dungeons,
        Self::Liquids,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ores => "ores",
            Self::Trees => "trees",
            Self::Vegetation => "vegetation",
            Self::Dungeons => "dungeons",
            Self::Liquids => "liquids",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ores" => Some(Self::Ores),
            "trees" => Some(Self::Trees),
            "vegetation" => Some(Self::Vegetation),
            "dungeons" => Some(Self::Dungeons),
            "liquids" => Some(Self::Liquids),
            _ => None,
        }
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
        let mut output = String::with_capacity(self.cells.len() * 20 + 100);
        output.push_str("{\"min_x\":");
        output.push_str(&self.min_chunk_x.to_string());
        output.push_str(",\"min_z\":");
        output.push_str(&self.min_chunk_z.to_string());
        output.push_str(",\"width\":");
        output.push_str(&self.width_blocks().to_string());
        output.push_str(",\"depth\":");
        output.push_str(&self.depth_blocks().to_string());
        output.push_str(",\"cells\":[");

        for (index, cell) in self.cells.iter().enumerate() {
            if index != 0 {
                output.push(',');
            }
            output.push_str("{\"x\":");
            output.push_str(&cell.world_x.to_string());
            output.push_str(",\"z\":");
            output.push_str(&cell.world_z.to_string());
            output.push_str(",\"h\":");
            output.push_str(&cell.height.to_string());
            output.push_str(",\"b\":");
            output.push_str(&cell.block_id.to_string());
            output.push('}');
        }

        output.push_str("]}");
        output
    }

    pub fn to_json_with_features(&self, features: &FeatureRegion) -> String {
        let mut output = self.to_json();
        output.pop();
        output.push_str(",\"features\":[");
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
