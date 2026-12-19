package net.minecraft.src;

import java.io.OutputStream;
import java.lang.reflect.Field;
import java.util.Random;

/** Emits a terrain+cave chunk using the extracted a1.0.17_02 cave path. */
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

        World world = (World) UnsafeAccess.allocate(World.class);
        world.snowCovered = snowCovered;
        world.randomSeed = seed;

        ChunkProviderGenerate generator = new ChunkProviderGenerate(world, seed);
        setChunkSeed(generator, chunkX, chunkZ);
        byte[] blocks = new byte[16 * 16 * 128];
        generator.generateTerrain(chunkX, chunkZ, blocks);
        generator.replaceSurfaceBlocks(chunkX, chunkZ, blocks);
        Field caveField = ChunkProviderGenerate.class.getDeclaredField("caveGenerator");
        caveField.setAccessible(true);
        MapGenBase caveGenerator = (MapGenBase) caveField.get(generator);
        caveGenerator.generate(generator, world, chunkX, chunkZ, blocks);
        try (OutputStream output = System.out) {
            output.write(blocks);
        }
    }

    private static void setChunkSeed(ChunkProviderGenerate generator, int chunkX, int chunkZ)
            throws ReflectiveOperationException {
        Field field = ChunkProviderGenerate.class.getDeclaredField("rand");
        field.setAccessible(true);
        Random random = (Random) field.get(generator);
        random.setSeed((long) chunkX * 341873128712L + (long) chunkZ * 132897987541L);
    }

    private static final class UnsafeAccess {
        private static final sun.misc.Unsafe UNSAFE = load();

        private static sun.misc.Unsafe load() {
            try {
                java.lang.reflect.Field field = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
                field.setAccessible(true);
                return (sun.misc.Unsafe) field.get(null);
            } catch (ReflectiveOperationException error) {
                throw new IllegalStateException("cannot access Unsafe", error);
            }
        }

        private static Object allocate(Class<?> type) {
            try {
                return UNSAFE.allocateInstance(type);
            } catch (InstantiationException error) {
                throw new IllegalStateException("cannot allocate " + type.getName(), error);
            }
        }
    }
}
