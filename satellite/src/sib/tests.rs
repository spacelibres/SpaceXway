//! Synthetic resource-grid checks for the non-default DCI path and SIB2/3.
//! Encodes arbitrary transport payloads, independently of the receiver's
//! rate matching and BCJR. No external generator required.
use super::*;
const ID: usize = 150;

fn bits(value: u32, n: usize) -> Vec<u8> {
    (0..n).rev().map(|i| ((value >> i) & 1) as u8).collect()
}

fn grant(grid: &mut Grid, rv: usize) {
    // 25 RB, CFI 2, 8 RB from zero, MCS 6, aggregation level 4.
    let mut msg = vec![1, 0];
    msg.extend(bits(25 * 7, 9));
    msg.extend(bits(6, 5));
    msg.extend([0; 4]);
    msg.extend(bits(rv as u32, 2));
    msg.extend([0; 3]);
    msg.extend(bits(0xffff ^ lte::crc(&msg, 0x1021, 16), 16));
    let code = lte::encode(&msg);
    let interleave = lte::conv_order(41);
    let scramble = lte::gold(5 << 9 | ID as u32, 288);
    let mut iq = scramble.into_iter().enumerate().map(|(i, b)| {
        let x = code[3 * interleave[i % 41] + i / 41 % 3];
        if b == 1 { -x } else { x }
    });
    for (l, k) in reg_order(ID, 2).into_iter().take(36) {
        for (c, value) in grid[l]
            .iter_mut()
            .enumerate()
            .skip(k)
            .take(if l == 0 { 6 } else { 4 })
        {
            if l != 0 || c % 3 != ID % 3 {
                *value = C::new(iq.next().unwrap(), iq.next().unwrap());
            }
        }
    }
}

fn rsc(input: &[u8]) -> (Vec<u8>, [u8; 6]) {
    let (mut a, mut b, mut c) = (0, 0, 0);
    let mut parity = Vec::new();
    for &u in input {
        let f = u ^ b ^ c;
        parity.push(f ^ a ^ c);
        (a, b, c) = (f, a, b);
    }
    let mut tail = [0; 6];
    for pair in tail.as_chunks_mut::<2>().0 {
        *pair = [b ^ c, a ^ c];
        (a, b, c) = (0, a, b);
    }
    (parity, tail)
}

fn traffic(grid: &mut Grid, sf: usize, rv: usize, size: usize) {
    // Repeated 0xa6 is a transport payload, not an ASN.1 message.
    let mut data = bits(0xa6, 8).repeat(size / 8);
    data.extend(bits(lte::crc(&data, 0x864cfb, 24), 24));
    let k = data.len();
    let (f1, f2) = match k {
        96 => (11, 24),
        200 => (13, 50),
        280 => (103, 210),
        _ => unreachable!(),
    };
    let second: Vec<_> = (0..k).map(|i| data[(f1 * i + f2 * i * i) % k]).collect();
    let (p1, t1) = rsc(&data);
    let (p2, t2) = rsc(&second);
    let mut streams = [data, p1, p2];
    for (i, b) in t1.into_iter().chain(t2).enumerate() {
        streams[i % 3].push(b);
    }
    let rows = (k + 4).div_ceil(32);
    let n = rows * 32;
    let mut ring = vec![None; 3 * n];
    for (j, stream) in streams.iter().enumerate() {
        let padded: Vec<_> = std::iter::repeat_n(None, n - stream.len())
            .chain(stream.iter().copied().map(Some))
            .collect();
        for (col, &perm) in lte::PT.iter().enumerate() {
            for row in 0..rows {
                let i = col * rows + row;
                let pos = if j == 0 { i } else { n + i * 2 + j - 1 };
                ring[pos] = padded[(perm + 32 * row + usize::from(j == 2)) % n];
            }
        }
    }
    let scramble = lte::gold(0xffff << 14 | (sf as u32) << 9 | ID as u32, 3000);
    let mut iq = ring
        .into_iter()
        .cycle()
        .skip(rows * (24 * rv + 2))
        .flatten()
        .zip(scramble)
        .map(|(b, c)| if b == c { 1. } else { -1. });
    for (l, row) in grid.iter_mut().enumerate().skip(2) {
        for (c, z) in row[..96].iter_mut().enumerate() {
            if (l % 7 == 0 && c % 6 == 0) || (l % 7 == 4 && c % 6 == 3) {
                continue;
            }
            *z = C::new(iq.next().unwrap(), iq.next().unwrap());
        }
    }
}

#[test]
fn eight_resource_blocks_and_two_control_symbols() {
    let mut grids = vec![vec![[C::ZERO; 300]; 14]; 7];
    for (grid, rv) in grids.iter_mut().zip([0, 2, 3, 1]) {
        grant(grid, rv);
        traffic(grid, 5, rv, 176);
    }
    traffic(&mut grids[5], 6, 0, 256);
    traffic(&mut grids[6], 1, 0, 72);
    let a = messages(&grids, ID, 0xffff);
    assert!(a.dci);
    assert_eq!(a.tbs, Some(176));
    assert_eq!(a.start, Some(0));
    assert_eq!(a.s1, Some("a6".repeat(22)));
    assert_eq!(a.s2, Some("a6".repeat(32)));
    assert_eq!(a.s3, Some("a6".repeat(9)));
    assert!(messages(&grids, ID, 0xfffe).s1.is_none());
    assert!(messages(&grids, ID + 1, 0xffff).s1.is_none());
}
