use seedmap::{A104TerrainGenerator, GenerationOptions, MinecraftVersion};
use std::env;
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut args = env::args().skip(1);
    let seed = required_argument(&mut args, "seed")?
        .parse::<i64>()
        .map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid seed: {error}"),
            )
        })?;
    let chunk_x = required_argument(&mut args, "chunk x")?
        .parse::<i32>()
        .map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid chunk x: {error}"),
            )
        })?;
    let chunk_z = required_argument(&mut args, "chunk z")?
        .parse::<i32>()
        .map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid chunk z: {error}"),
            )
        })?;
    let snow_covered = args.next().as_deref() == Some("1");
    let populated = args.next().as_deref() == Some("populated");
    let version = match args.next().as_deref() {
        Some("a1.0.5") => MinecraftVersion::A105,
        Some("a1.0.6") => MinecraftVersion::A106,
        Some("a1.0.6_01") => MinecraftVersion::A10601,
        Some("a1.0.6_03") => MinecraftVersion::A10603,
        Some("a1.0.7") => MinecraftVersion::A107,
        Some("a1.0.8_01") => MinecraftVersion::A10801,
        Some("a1.0.9") => MinecraftVersion::A109,
        Some("a1.0.10") => MinecraftVersion::A1010,
        Some("a1.0.11") => MinecraftVersion::A1011,
        Some("a1.0.12") => MinecraftVersion::A1012,
        Some("a1.0.13") => MinecraftVersion::A1013,
        Some("a1.0.15") => MinecraftVersion::A1015,
        Some("a1.0.17_02") => MinecraftVersion::A1017_02,
        Some("a1.2.3") => MinecraftVersion::A123,
        Some("a1.2.6") => MinecraftVersion::A126,
        _ => MinecraftVersion::A104,
    };
    let process_mushroom_light = args.next().as_deref() == Some("mushroom_light");

    let mut generator = A104TerrainGenerator::with_version(seed, version, snow_covered);
    let chunk = if populated {
        generator.generate_populated_chunk_with_options(
            chunk_x,
            chunk_z,
            GenerationOptions {
                process_mushroom_light,
            },
        )
    } else {
        generator.generate_chunk_blocks(chunk_x, chunk_z)
    };
    io::stdout().write_all(&chunk.blocks)
}

fn required_argument(args: &mut impl Iterator<Item = String>, name: &str) -> io::Result<String> {
    args.next().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
        format!(
            "usage: dump-chunk <seed> <chunk x> <chunk z> [snow: 0|1] [populated] [version] [mushroom_light]; missing {name}"
        ),
        )
    })
}
