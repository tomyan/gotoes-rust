//! SHA-256 (FIPS 180-4), for the rollup ID. No crate of the workspace
//! depends on a SHA-256 crate, and adding one is the founder's decision
//! (`sha2` is in `Cargo.lock` through `postgres-protocol`; `TIDY.md`,
//! "2026-12-05, slice D1", item 1), so the function is written here. Go:
//! `crypto/sha256.Sum256`.

#[cfg(test)]
mod tests;

/// The first 32 bits of the fractional parts of the cube roots of the
/// first 64 primes (FIPS 180-4, section 4.2.2).
const ROUND_CONSTANTS: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// The first 32 bits of the fractional parts of the square roots of the
/// first eight primes (FIPS 180-4, section 5.3.3).
const INITIAL_HASH: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

/// The SHA-256 digest of `data`.
pub(crate) fn sha256(data: &[u8]) -> [u8; 32] {
    let mut hash = INITIAL_HASH;
    for block in padded(data).chunks_exact(64) {
        compress(&mut hash, block);
    }
    let mut digest = [0; 32];
    for (bytes, word) in digest.chunks_exact_mut(4).zip(hash) {
        bytes.copy_from_slice(&word.to_be_bytes());
    }
    digest
}

/// `data` followed by the bit 1, zero bits up to 56 bytes past a multiple
/// of 64, and the length of `data` in bits as a big-endian 64-bit integer
/// (FIPS 180-4, section 5.1.1).
fn padded(data: &[u8]) -> Vec<u8> {
    // A slice's length in bits fits in 64 bits on every target Rust
    // supports; the standard limits a slice to isize::MAX bytes.
    let bits = u64::try_from(data.len())
        .unwrap_or(u64::MAX)
        .wrapping_mul(8);
    // The 0x80 byte and the eight bytes of the length take nine bytes.
    let padded_length = (data.len() + 9).next_multiple_of(64);
    let mut message = Vec::with_capacity(padded_length);
    message.extend_from_slice(data);
    message.push(0x80);
    message.resize(padded_length - 8, 0);
    message.extend_from_slice(&bits.to_be_bytes());
    message
}

/// Applies one 64-byte block to `hash` (FIPS 180-4, section 6.2.2).
fn compress(hash: &mut [u32; 8], block: &[u8]) {
    let schedule = schedule(block);
    let mut working = *hash;
    for (constant, word) in ROUND_CONSTANTS.iter().zip(schedule) {
        round(&mut working, constant.wrapping_add(word));
    }
    for (value, added) in hash.iter_mut().zip(working) {
        *value = value.wrapping_add(added);
    }
}

/// The 64 words of the message schedule of one block.
fn schedule(block: &[u8]) -> [u32; 64] {
    let mut words = [0; 64];
    for (word, bytes) in words.iter_mut().zip(block.chunks_exact(4)) {
        *word = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }
    for index in 16..64 {
        let before15 = words[index - 15];
        let before2 = words[index - 2];
        let sigma0 = before15.rotate_right(7) ^ before15.rotate_right(18) ^ (before15 >> 3);
        let sigma1 = before2.rotate_right(17) ^ before2.rotate_right(19) ^ (before2 >> 10);
        words[index] = words[index - 16]
            .wrapping_add(sigma0)
            .wrapping_add(words[index - 7])
            .wrapping_add(sigma1);
    }
    words
}

/// One round on the working variables `a` to `h`, given the round's
/// constant added to its word of the schedule.
#[expect(
    clippy::many_single_char_names,
    reason = "FIPS 180-4 names the eight working variables a to h"
)]
fn round(working: &mut [u32; 8], constant_and_word: u32) {
    let [a, b, c, d, e, f, g, h] = *working;
    let sum1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
    // FIPS 180-4's `Ch` and `Maj`, written with `+` over terms that share
    // no bit, where the standard writes `^`: on such terms `+`, `^` and `|`
    // agree, and no sum can carry or overflow. Written so, a change of one
    // operator changes the digest; with `^` between disjoint terms, a
    // change to `|` would not, and the mutation gate could not tell.
    let choice = (e & f) + (!e & g);
    let first = h
        .wrapping_add(sum1)
        .wrapping_add(choice)
        .wrapping_add(constant_and_word);
    let sum0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
    let majority = (a & b) + (c & (a ^ b));
    let second = sum0.wrapping_add(majority);
    *working = [
        first.wrapping_add(second),
        a,
        b,
        c,
        d.wrapping_add(first),
        e,
        f,
        g,
    ];
}
