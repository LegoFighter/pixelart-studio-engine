//! How two pictures are held against each other.

#[test]
fn apart_counts_pixels_and_finds_the_furthest_channel() {
    let a = [10, 20, 30, 40, 50, 60, 70, 80, 90];
    assert_eq!(pxs_port::apart(&a, &a), (0, 0));
    // one level in one channel of the first pixel; two channels of the last, the further one down by 80
    let b = [10, 21, 30, 40, 50, 60, 75, 0, 90];
    assert_eq!(pxs_port::apart(&a, &b), (2, 80));
}
