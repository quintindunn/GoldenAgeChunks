package net.minecraft.src;

import java.io.File;
import java.io.OutputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;

/**
 * Emits one unpopulated generated chunk through the original provider.
 *
 * This intentionally calls provideChunk instead of obfuscated private helper
 * names. That keeps the adapter usable across the alpha mapping changes while
 * still exercising terrain, surface replacement, and cave carving together.
 */
public final class ReferenceChunkDump {
    private ReferenceChunkDump() {}

    public static void main(String[] args) throws Exception {
        if (args.length < 4) {
            throw new IllegalArgumentException(
                    "usage: ReferenceChunkDump <seed> <chunk x> <chunk z> <snow: 0|1>");
        }

        long seed = Long.parseLong(args[0]);
        int chunkX = Integer.parseInt(args[1]);
        int chunkZ = Integer.parseInt(args[2]);
        boolean snowCovered = "1".equals(args[3]);

        File root = new File(System.getProperty("java.io.tmpdir"), "minecraft-seed-map-alpha");
        root.mkdirs();
        World world = createWorld(root, seed);
        setSeedFields(world, seed);
        setSnowField(world, snowCovered);

        ChunkProviderGenerate generator = new ChunkProviderGenerate(world, seed);
        Chunk chunk = generator.provideChunk(chunkX, chunkZ);
        try (OutputStream output = System.out) {
            output.write(chunk.blocks);
        }
    }

    private static World createWorld(File root, long seed) throws Exception {
        Constructor<World> constructor = World.class.getConstructor(File.class, String.class, long.class);
        // The old World constructor treats a zero seed as a request for a new
        // random seed. We overwrite its seed fields immediately afterward;
        // alpha 1.2.x has a world-provider constructor and does not need this
        // workaround, but using it here keeps one adapter source portable.
        long constructorSeed = seed == 0L && !hasWorldProvider() ? 1L : seed;
        return constructor.newInstance(
                root, "seed-" + seed + "-" + System.nanoTime(), constructorSeed);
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
                    return;
                }
            } catch (NoSuchFieldException ignored) {
                // Alpha 1.2.x derives snow from biome temperature instead.
            }
        }
    }
}
