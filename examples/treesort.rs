#![feature(random)]

use std::random::random;

use bst::BinarySearchTree;

fn main() {
    let random: Vec<u8> = (0..1000).map(|_| random::<u8>(..)).collect();
    println!("{:?}", &random[..16]);
    let bst = BinarySearchTree::from_iter(random);
    let sorted: Vec<u8> = bst.into_iter().collect();
    assert!(sorted.is_sorted());
    println!("{:?}", &sorted[..16]);
}
