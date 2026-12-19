#![cfg_attr(docsrs, feature(doc_cfg))]
#![doc = include_str!("../README.md")]
#![no_std]

use core::hint::black_box;

use zeroize::Zeroize as _;

pub use group;

pub(crate) fn u8_from_bool(bit_ref: &mut bool) -> u8 {
  let bit_ref = black_box(bit_ref);

  let mut bit = black_box(*bit_ref);
  let res = black_box(u8::from(bit));
  bit.zeroize();
  debug_assert_eq!((res | 1), 1);

  bit_ref.zeroize();
  res
}

mod field;
pub use field::{Repr48, FieldP, FieldQ};

mod point;
pub use point::{Helios383Point, Selene383Point};

mod ciphersuite;
pub use crate::ciphersuite::*;
