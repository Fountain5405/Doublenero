// Two 383-bit prime fields over `crypto_bigint`'s `Residue` (Montgomery form), modelled on
// `dalek-ff-group` 0.5.0 `src/field.rs`. All modular reduction is done by `crypto_bigint`
// (`Residue` arithmetic, `Residue::new`, `Uint::rem`); there is no hand-written reduction.

/// The 48-byte little-endian encoding of a field element.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Repr48(pub [u8; 48]);
impl Default for Repr48 {
  fn default() -> Self {
    Repr48([0; 48])
  }
}
impl AsRef<[u8]> for Repr48 {
  fn as_ref(&self) -> &[u8] {
    &self.0
  }
}
impl AsMut<[u8]> for Repr48 {
  fn as_mut(&mut self) -> &mut [u8] {
    &mut self.0
  }
}

macro_rules! field {
  (
    $module: ident,
    $Field: ident,
    $modulus: literal,
    $S: literal,
    $generator: literal,
    $root_of_unity: literal,
    $root_of_unity_inv: literal,
    $two_inv: literal,
    $delta: literal,
    $t_minus_1_over_2: literal,
  ) => {
    mod $module {
      use core::{
        iter::{Product, Sum},
        ops::*,
      };

      use zeroize::Zeroize;
      use rand_core::RngCore;

      use subtle::{Choice, CtOption, ConstantTimeEq, ConstantTimeLess, ConditionallySelectable};

      use crypto_bigint::{
        Encoding, Integer, NonZero, U384, U768,
        modular::constant_mod::{Residue, ResidueParams},
        impl_modulus,
      };

      use group::ff::{Field, PrimeField, FieldBits, PrimeFieldBits, FromUniformBytes};

      use super::Repr48;

      const MODULUS: U384 = U384::from_be_hex($modulus);
      const WIDE_MODULUS: U768 = U384::ZERO.concat(&MODULUS);

      impl_modulus!(FieldModulus, U384, $modulus);
      type ResidueType = Residue<FieldModulus, { FieldModulus::LIMBS }>;

      /// A prime field element.
      #[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Zeroize)]
      #[repr(transparent)]
      pub struct $Field(ResidueType);

      // Reduce a little-endian integer of at most 96 bytes modulo the field's prime.
      fn reduce_le(bytes: &[u8]) -> $Field {
        let mut wide = [0u8; 96];
        wide[.. bytes.len()].copy_from_slice(bytes);
        let reduced = U768::from_le_bytes(wide).rem(&NonZero::new(WIDE_MODULUS).unwrap());
        wide.zeroize();
        $Field(ResidueType::new(&U384::from_le_slice(&reduced.to_le_bytes()[.. 48])))
      }

      impl $Field {
        /// Create a field element from a `U384`, reducing it by the modulus.
        pub const fn from_u384(value: &U384) -> Self {
          Self(ResidueType::new(value))
        }
      }

      impl ConstantTimeEq for $Field {
        fn ct_eq(&self, other: &Self) -> Choice {
          self.0.ct_eq(&other.0)
        }
      }
      impl ConditionallySelectable for $Field {
        fn conditional_select(a: &Self, b: &Self, choice: Choice) -> Self {
          Self(ResidueType::conditional_select(&a.0, &b.0, choice))
        }
      }

      macro_rules! op {
        ($Op: ident, $op: ident, $OpAssign: ident, $op_assign: ident, $f: ident) => {
          impl $Op for $Field {
            type Output = $Field;
            fn $op(self, b: $Field) -> $Field {
              $Field(self.0.$f(&b.0))
            }
          }
          impl $Op<&$Field> for $Field {
            type Output = $Field;
            fn $op(self, b: &$Field) -> $Field {
              $Field(self.0.$f(&b.0))
            }
          }
          impl $OpAssign for $Field {
            fn $op_assign(&mut self, b: $Field) {
              *self = $Op::$op(*self, b);
            }
          }
          impl $OpAssign<&$Field> for $Field {
            fn $op_assign(&mut self, b: &$Field) {
              *self = $Op::$op(*self, b);
            }
          }
        };
      }
      op!(Add, add, AddAssign, add_assign, add);
      op!(Sub, sub, SubAssign, sub_assign, sub);
      op!(Mul, mul, MulAssign, mul_assign, mul);

      impl Neg for $Field {
        type Output = $Field;
        fn neg(self) -> $Field {
          $Field(self.0.neg())
        }
      }
      impl Neg for &$Field {
        type Output = $Field;
        fn neg(self) -> $Field {
          -*self
        }
      }

      impl Sum for $Field {
        fn sum<I: Iterator<Item = $Field>>(iter: I) -> $Field {
          iter.fold($Field::ZERO, |a, b| a + b)
        }
      }
      impl<'a> Sum<&'a $Field> for $Field {
        fn sum<I: Iterator<Item = &'a $Field>>(iter: I) -> $Field {
          iter.copied().sum()
        }
      }
      impl Product for $Field {
        fn product<I: Iterator<Item = $Field>>(iter: I) -> $Field {
          iter.fold($Field::ONE, |a, b| a * b)
        }
      }
      impl<'a> Product<&'a $Field> for $Field {
        fn product<I: Iterator<Item = &'a $Field>>(iter: I) -> $Field {
          iter.copied().product()
        }
      }

      macro_rules! from_uint {
        ($uint: ident) => {
          impl From<$uint> for $Field {
            fn from(a: $uint) -> $Field {
              $Field(ResidueType::new(&U384::from(a)))
            }
          }
        };
      }
      from_uint!(u8);
      from_uint!(u16);
      from_uint!(u32);
      from_uint!(u64);

      impl Field for $Field {
        const ZERO: Self = Self(ResidueType::ZERO);
        const ONE: Self = Self(ResidueType::ONE);

        fn random(mut rng: impl RngCore) -> Self {
          let mut bytes = [0; 96];
          rng.fill_bytes(&mut bytes);
          let res = reduce_le(&bytes);
          bytes.zeroize();
          res
        }

        fn square(&self) -> Self {
          Self(self.0.square())
        }
        fn double(&self) -> Self {
          Self(self.0.add(&self.0))
        }

        fn invert(&self) -> CtOption<Self> {
          let (inv, exists) = self.0.invert();
          CtOption::new(Self(inv), exists.into())
        }

        // Variable time is acceptable for this port (see PORT-SPEC.md).
        fn sqrt(&self) -> CtOption<Self> {
          let bytes = U384::from_be_hex($t_minus_1_over_2).to_le_bytes();
          let mut tm1d2 = [0u64; 6];
          for (limb, chunk) in tm1d2.iter_mut().zip(bytes.chunks_exact(8)) {
            *limb = u64::from_le_bytes(chunk.try_into().unwrap());
          }
          ff::helpers::sqrt_tonelli_shanks(self, tm1d2)
        }

        fn sqrt_ratio(num: &Self, div: &Self) -> (Choice, Self) {
          ff::helpers::sqrt_ratio_generic(num, div)
        }
      }

      impl PrimeField for $Field {
        type Repr = Repr48;

        const MODULUS: &'static str = concat!("0x", $modulus);

        const NUM_BITS: u32 = 383;
        const CAPACITY: u32 = 382;

        const TWO_INV: Self = Self(ResidueType::new(&U384::from_be_hex($two_inv)));

        // The smallest quadratic non-residue. It has NOT been shown to generate the whole
        // multiplicative group (that needs the factorisation of modulus - 1).
        const MULTIPLICATIVE_GENERATOR: Self = Self(ResidueType::new(&U384::from_u64($generator)));
        const S: u32 = $S;

        const ROOT_OF_UNITY: Self = Self(ResidueType::new(&U384::from_be_hex($root_of_unity)));
        const ROOT_OF_UNITY_INV: Self =
          Self(ResidueType::new(&U384::from_be_hex($root_of_unity_inv)));

        const DELTA: Self = Self(ResidueType::new(&U384::from_be_hex($delta)));

        fn from_repr(bytes: Repr48) -> CtOption<Self> {
          let res = U384::from_le_bytes(bytes.0);
          CtOption::new(Self(ResidueType::new(&res)), res.ct_lt(&MODULUS))
        }
        fn to_repr(&self) -> Repr48 {
          Repr48(self.0.retrieve().to_le_bytes())
        }

        fn is_odd(&self) -> Choice {
          self.0.retrieve().is_odd()
        }
      }

      impl PrimeFieldBits for $Field {
        type ReprBits = [u8; 48];

        fn to_le_bits(&self) -> FieldBits<Self::ReprBits> {
          self.to_repr().0.into()
        }

        fn char_le_bits() -> FieldBits<Self::ReprBits> {
          MODULUS.to_le_bytes().into()
        }
      }

      impl FromUniformBytes<64> for $Field {
        fn from_uniform_bytes(bytes: &[u8; 64]) -> Self {
          reduce_le(bytes)
        }
      }
      impl FromUniformBytes<96> for $Field {
        fn from_uniform_bytes(bytes: &[u8; 96]) -> Self {
          reduce_le(bytes)
        }
      }

      #[test]
      fn test_field() {
        ff_group_tests::prime_field::test_prime_field_bits::<_, $Field>(&mut rand_core::OsRng);
      }
    }
    pub use $module::$Field;
  };
}

// Constants from the kit's vectors/constants.json.
field!(
  field_p,
  FieldP,
  "7fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff45",
  2,
  2,
  "24617df95ff4730f48097cfdb015c9a42247112994425c260e338b12dde4b0a4da30b000cb8732e0d43bd5336eddd6da",
  "5b9e8206a00b8cf0b7f683024fea365bddb8eed66bbda3d9f1cc74ed221b4f5b25cf4fff3478cd1f2bc42acc9122286b",
  "3fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffa3",
  "000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000010",
  "0fffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffe8",
);

field!(
  field_q,
  FieldQ,
  "7fffffffffffffffffffffffffffffffffffffffffffffffb63ee99829cad5ad95c413bf422c18410871b8078482190f",
  1,
  5,
  "7fffffffffffffffffffffffffffffffffffffffffffffffb63ee99829cad5ad95c413bf422c18410871b8078482190e",
  "7fffffffffffffffffffffffffffffffffffffffffffffffb63ee99829cad5ad95c413bf422c18410871b8078482190e",
  "3fffffffffffffffffffffffffffffffffffffffffffffffdb1f74cc14e56ad6cae209dfa1160c208438dc03c2410c88",
  "000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000019",
  "1fffffffffffffffffffffffffffffffffffffffffffffffed8fba660a72b56b657104efd08b0610421c6e01e1208643",
);
