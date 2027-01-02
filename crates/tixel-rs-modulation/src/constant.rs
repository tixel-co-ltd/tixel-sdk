pub fn constant(amplitude: u8, dst: &mut Vec<u8>) {
    dst.clear();
    dst.reserve(2);
    dst.push(amplitude);
    dst.push(amplitude);
}
