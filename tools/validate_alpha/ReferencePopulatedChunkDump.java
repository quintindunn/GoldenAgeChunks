package net.minecraft.src;

import java.io.File;
import java.io.OutputStream;
import java.lang.reflect.Field;

/** Emits a complete populated alpha chunk, including every placed feature. */
public final class ReferencePopulatedChunkDump {
    private ReferencePopulatedChunkDump() {}

    public static void main(String[] args) throws Exception {
        if (args.length < 4) {
            throw new IllegalArgumentException(
                    "usage: ReferencePopulatedChunkDump <seed> <chunk x> <chunk z> <snow: 0|1>");
        }

        long seed = Long.parseLong(args[0]);
        int chunkX = Integer.parseInt(args[1]);
        int chunkZ = Integer.parseInt(args[2]);
        boolean snowCovered = "1".equals(args[3]);

        File root = new File(System.getProperty("java.io.tmpdir"), "minecraft-seed-map-alpha-populated");
        root.mkdirs();
        World world = new World(
                root,
                "seed-" + seed + "-" + chunkX + "-" + chunkZ + "-" + System.nanoTime(),
                seed == 0L && !hasWorldProvider() ? 1L : seed);
        setSeedFields(world, seed);
        setSnowField(world, snowCovered);
        replaceProvider(world, seed);

        // The historical provider populates a chunk only after its east,
        // south, and southeast neighbors exist. Load a 3x3 neighborhood so
        // the target receives exactly the same population opportunity as the
        // original world pipeline.
        for (int x = chunkX - 1; x <= chunkX + 1; ++x) {
            for (int z = chunkZ - 1; z <= chunkZ + 1; ++z) {
                world.getChunkFromChunkCoords(x, z);
            }
        }

        Chunk chunk = world.getChunkFromChunkCoords(chunkX, chunkZ);
        try (OutputStream output = System.out) {
            output.write(chunk.blocks);
        }
    }

    private static boolean hasWorldProvider() {
        try {
            Class.forName("net.minecraft.src.WorldProvider");
            return true;
        } catch (ClassNotFoundException ignored) {
            return false;
        }
    }

    private static void setSeedFields(World world, long seed) throws Exception {
        for (String name : new String[]{"randomSeed", "s"}) {
            try {
                Field field = World.class.getDeclaredField(name);
                field.setAccessible(true);
                if (field.getType() == long.class) {
                    field.setLong(world, seed);
                }
            } catch (NoSuchFieldException ignored) {
                // This mapping does not expose this historical field name.
            }
        }
    }

    private static void setSnowField(World world, boolean snowCovered) throws Exception {
        for (String name : new String[]{"snowCovered", "c"}) {
            try {
                Field field = World.class.getDeclaredField(name);
                field.setAccessible(true);
                if (field.getType() == boolean.class) {
                    field.setBoolean(world, snowCovered);
                }
            } catch (NoSuchFieldException ignored) {
                // Alpha 1.2.x derives snow from biome temperature instead.
            }
        }
    }

    private static void replaceProvider(World world, long seed) throws Exception {
        IChunkProvider provider = new ChunkProviderLoadOrGenerate(
                world, null, new ChunkProviderGenerate(world, seed));
        for (Field field : World.class.getDeclaredFields()) {
            if (field.getType().isAssignableFrom(provider.getClass())) {
                field.setAccessible(true);
                field.set(world, provider);
                return;
            }
        }
        throw new IllegalStateException("could not replace the world chunk provider");
    }
}
