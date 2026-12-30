use observatory_engine::Demo;
#[test]
fn formats() {
    let t = 1750000000.;
    let mut d = Demo::new(t).unwrap();
    for (view, rotate) in [("split", 0), ("radar", 90), ("sky", 270), ("decodes", 180)] {
        let q = format!("?view={view}&rotate={rotate}&palette=eink&w=403&h=230&bits=1");
        let p = d.picture(&format!("api/frame.png{q}"), t).unwrap();
        let dec = png::Decoder::new(&p[..]);
        let mut reader = dec.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!(
            (info.width, info.height, info.bit_depth),
            (403, 230, png::BitDepth::One)
        );
        assert!(buf.contains(&0));
        let b = d.picture(&format!("api/frame.bmp{q}"), t).unwrap();
        assert_eq!(&b[..2], b"BM");
        assert_eq!(
            u32::from_le_bytes(b[2..6].try_into().unwrap()) as usize,
            b.len()
        );
    }
    assert!(d.picture("api/frame.png?view=x", t).is_err());
    assert!(d.picture("api/frame.png?bits=3", t).is_err());
    let p = d.picture("api/frame.png", t).unwrap();
    assert_eq!(&p[16..24], &[0, 0, 3, 32, 0, 0, 1, 224]);
}
