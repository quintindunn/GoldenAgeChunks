//! Minecraft seed parsing.

/// Parse a Minecraft-style seed field. Numeric values are preserved; text
/// seeds use Java's String.hashCode, matching the old client behavior.
pub fn parse_seed(input: &str) -> i64 {
    let trimmed = input.trim();
    if let Ok(seed) = trimmed.parse::<i64>() {
        return seed;
    }

    let mut hash: i32 = 0;
    for unit in trimmed.encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(unit as i32);
    }
    hash as i64
}
