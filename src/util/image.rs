use std::sync::LazyLock;

pub static LOOKUP_TABLE_5_BIT_TO_8_BIT: [u8; 32] = [
    0, 8, 16, 25, 33, 41, 49, 58, 66, 74, 82, 90, 99, 107, 115, 123, 132, 140, 148, 156, 165, 173,
    181, 189, 197, 206, 214, 222, 230, 239, 247, 255,
];

pub static LOOKUP_TABLE_6_BIT_TO_8_BIT: [u8; 64] = [
    0, 4, 8, 12, 16, 20, 24, 28, 32, 36, 40, 45, 49, 53, 57, 61, 65, 69, 73, 77, 81, 85, 89, 93,
    97, 101, 105, 109, 113, 117, 121, 125, 130, 134, 138, 142, 146, 150, 154, 158, 162, 166, 170,
    174, 178, 182, 186, 190, 194, 198, 202, 206, 210, 215, 219, 223, 227, 231, 235, 239, 243, 247,
    251, 255,
];

fn make_reverse_lookup_table_8_bit_to_n_bit<const N: usize>(
    in_table: [u8; N],
) -> [Option<u8>; 256] {
    let mut out_table: [Option<u8>; 256] = [None; 256];
    for (in_, out) in in_table.iter().enumerate() {
        out_table[*out as usize] = Some(in_ as u8);
    }

    out_table
}

pub static LOOKUP_TABLE_8_BIT_TO_5_BIT: LazyLock<[Option<u8>; 256]> =
    LazyLock::new(|| make_reverse_lookup_table_8_bit_to_n_bit(LOOKUP_TABLE_5_BIT_TO_8_BIT));

pub static LOOKUP_TABLE_8_BIT_TO_6_BIT: LazyLock<[Option<u8>; 256]> =
    LazyLock::new(|| make_reverse_lookup_table_8_bit_to_n_bit(LOOKUP_TABLE_6_BIT_TO_8_BIT));

// Stolen from image crate
pub fn enc565_decode(value: u16) -> [u8; 3] {
    let red = (value >> 11) & 0x1F;
    let green = (value >> 5) & 0x3F;
    let blue = (value) & 0x1F;
    [
        LOOKUP_TABLE_5_BIT_TO_8_BIT[red as usize] as u8,
        LOOKUP_TABLE_6_BIT_TO_8_BIT[green as usize] as u8,
        LOOKUP_TABLE_5_BIT_TO_8_BIT[blue as usize] as u8,
    ]
}
