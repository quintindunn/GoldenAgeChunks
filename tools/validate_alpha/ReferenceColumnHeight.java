package net.minecraft.src;

import java.io.File;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;

/** Emits the top non-air block height and id at one world coordinate. */
public final class ReferenceColumnHeight {
    private ReferenceColumnHeight() {}

    public static void main(String[] args) throws Exception {
        if (args.length < 4) {
            throw new IllegalArgumentException(
                    "usage: ReferenceColumnHeight <seed> <world x> <world z> <snow: 0|1>");
        }
        long seed = Long.parseLong(args[0]);
        int worldX = Integer.parseInt(args[1]);
        int worldZ = Integer.parseInt(args[2]);
        boolean snowCovered = "1".equals(args[3]);
        int chunkX = Math.floorDiv(worldX, 16);
        int chunkZ = Math.floorDiv(worldZ, 16);
        int localX = Math.floorMod(worldX, 16);
        int localZ = Math.floorMod(worldZ, 16);

        File root = new File(System.getProperty("java.io.tmpdir"), "minecraft-seed-map-column");
        root.mkdirs();
        long constructorSeed = seed == 0L && !hasWorldProvider() ? 1L : seed;
        Constructor<World> constructor = World.class.getConstructor(File.class, String.class, long.class);
        World world = constructor.newInstance(
                root, "seed-" + seed + "-" + worldX + "-" + worldZ + "-" + System.nanoTime(), constructorSeed);
        setSeedFields(world, seed);
        setSnowField(world, snowCovered);

        Chunk chunk = new ChunkProviderGenerate(world, seed).provideChunk(chunkX, chunkZ);
        int top = 0;
        int block = 0;
        for (int y = 127; y >= 0; --y) {
            int candidate = chunk.blocks[(localX << 11) | (localZ << 7) | y] & 255;
            if (candidate != 0) {
                top = y;
                block = candidate;
                break;
            }
        }
        System.out.println(top + " " + block);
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
            } catch (NoSuchFieldException ignored) {}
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
            } catch (NoSuchFieldException ignored) {}
        }
    }
}
