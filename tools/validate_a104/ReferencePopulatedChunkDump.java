package net.minecraft.src;

import java.io.File;
import java.io.FileOutputStream;
import java.io.OutputStream;

/** Emits a populated chunk from the original a1.0.4 world pipeline. */
public final class ReferencePopulatedChunkDump {
    private ReferencePopulatedChunkDump() {}

    public static void main(String[] args) throws Exception {
        if (args.length < 4) {
            throw new IllegalArgumentException("usage: ReferencePopulatedChunkDump <seed> <chunk x> <chunk z> <snow: 0|1>");
        }
        long seed = Long.parseLong(args[0]);
        int chunkX = Integer.parseInt(args[1]);
        int chunkZ = Integer.parseInt(args[2]);
        boolean snowCovered = "1".equals(args[3]);
        File root = new File(System.getProperty("java.io.tmpdir"), "minecraft-seed-map-reference");
        String worldName = "seed-" + seed + "-" + chunkX + "-" + chunkZ + "-" + System.nanoTime();
        File saveDirectory = new File(root, worldName);
        saveDirectory.mkdirs();
        NBTTagCompound data = new NBTTagCompound();
        long constructorSeed = seed == 0L ? 1L : seed;
        data.setLong("RandomSeed", constructorSeed);
        data.setInteger("SpawnX", 0);
        data.setInteger("SpawnY", 64);
        data.setInteger("SpawnZ", 0);
        data.setLong("Time", 0L);
        data.setLong("SizeOnDisk", 0L);
        data.setBoolean("SnowCovered", snowCovered);
        NBTTagCompound level = new NBTTagCompound();
        level.setCompoundTag("Data", data);
        try (FileOutputStream output = new FileOutputStream(new File(saveDirectory, "level.dat"))) {
            CompressedStreamTools.writeCompressed(level, output);
        }
        World world = new World(root, worldName, constructorSeed);
        if (seed == 0L) {
            world.randomSeed = 0L;
            java.lang.reflect.Field providerField = World.class.getDeclaredField("chunkProvider");
            providerField.setAccessible(true);
            providerField.set(world, new ChunkProviderLoadOrGenerate(
                    world, null, new ChunkProviderGenerate(world, 0L)));
        }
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
}
