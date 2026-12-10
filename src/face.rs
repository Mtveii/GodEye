use image::imageops::FilterType;

pub fn dhash(bytes: &[u8]) -> Option<u64> {
    let image = image::load_from_memory(bytes).ok()?;
    let gray = image.to_luma8();
    let small = image::imageops::resize(&gray, 9, 8, FilterType::Triangle);
    let mut hash = 0u64;
    for y in 0..8 {
        for x in 0..8 {
            let left = small.get_pixel(x, y).0[0];
            let right = small.get_pixel(x + 1, y).0[0];
            if left > right {
                hash |= 1 << (y * 8 + x);
            }
        }
    }
    Some(hash)
}

pub fn distance(left: u64, right: u64) -> u32 {
    (left ^ right).count_ones()
}

pub fn is_match(reference: &[u8], candidate: &[u8], threshold: u32) -> bool {
    match (dhash(reference), dhash(candidate)) {
        (Some(left), Some(right)) => distance(left, right) <= threshold,
        _ => false,
    }
}
