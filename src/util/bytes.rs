use byteorder::{ByteOrder, LittleEndian};

const NOT_ENOUGH_BYTES: &str = "Not enough bytes";

pub fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, &str> {
    let slice = bytes
        .get(offset..)
        .ok_or(NOT_ENOUGH_BYTES)?
        .get(..2)
        .ok_or(NOT_ENOUGH_BYTES)?;
    Ok(LittleEndian::read_u16(slice))
}

pub fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, &str> {
    let slice = bytes
        .get(offset..)
        .ok_or(NOT_ENOUGH_BYTES)?
        .get(..4)
        .ok_or(NOT_ENOUGH_BYTES)?;
    Ok(LittleEndian::read_u32(slice))
}

pub fn u16_max_is_none(input: u16) -> Option<u16> {
    match input {
        u16::MAX => None,
        _ => Some(input),
    }
}

pub fn u16_none_is_max(input: Option<u16>) -> u16 {
    match input {
        Some(val) => val,
        None => u16::MAX,
    }
}

// Mostly AI, except it didn't actually convert the chunk into a number...

pub fn all_zeros(bytes: &[u8]) -> bool {
    // Step 1: check in 8-byte chunks
    let (chunks, remainder) = bytes.as_chunks::<8>();
    for chunk in chunks {
        if LittleEndian::read_u64(chunk) != 0 {
            return false;
        }
    }

    // Step 2: check remaining bytes
    remainder.iter().all(|&b| b == 0)
}

pub fn all_zeros_or_ones(bytes: &[u8]) -> bool {
    // Step 1: check in 8-byte chunks
    let (chunks, remainder) = bytes.as_chunks::<8>();
    for chunk in chunks {
        let chunk_number = LittleEndian::read_u64(chunk);
        if chunk_number != 0 && chunk_number != !0u64 {
            return false;
        }
    }

    // Step 2: check remaining bytes
    remainder.iter().all(|&b| b == 0)
}

pub fn copy_in(
    bytes: &mut [u8],
    location: usize,
    count: usize,
    bytes_to_copy: &[u8],
) -> Result<(), &'static str> {
    if count != bytes_to_copy.len() {
        return Err("Bytes to copy invalid length");
    }
    let end = location.checked_add(count).ok_or("overflow")?;
    let dest = bytes.get_mut(location..end).ok_or("out of bounds")?;
    dest.copy_from_slice(bytes_to_copy);
    Ok(())
}

pub fn compare_slices(a: &[u8], b: &[u8], verbose: bool) -> Result<bool, &'static str> {
    let b = &b[0..a.len()];
    let mut matches = true;
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        if a != b {
            println!("!0x{:06x} {:02x} {:02x}", i, a, b);
            matches = false;
        } else {
            if verbose {
                println!(" 0x{:06x} {:02x} {:02x}", i, a, b);
            }
        }
    }
    println!("Matches? {}", matches);
    Ok(matches)
}
