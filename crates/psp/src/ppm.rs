/// Make a PPM image file from RGB bytes.
pub fn encode(rgb: &[u8], width: usize, height: usize) -> Vec<u8> {
    let mut file = format!("P6\n{width} {height}\n255\n").into_bytes();
    file.extend_from_slice(rgb);
    file
}
