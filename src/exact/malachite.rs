//! Portable integer backend implemented using Malachite.
use malachite_base::num::{
    arithmetic::traits::{Abs, DivRem, Gcd, Lcm, Mod, Pow, Sign},
    basic::traits::Zero,
};
use malachite_nz::integer::Integer;
use std::{
    cmp::Ordering,
    fmt,
    ops::{Add, Div, Mul, Neg, Rem, Sub},
    str::FromStr,
};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Z(Integer);

impl Z {
    pub fn zero() -> Self {
        Self(Integer::ZERO)
    }

    pub fn sign(&self) -> i32 {
        match self.0.sign() {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.0 == Integer::ZERO
    }

    pub fn abs(&self) -> Self {
        Self((&self.0).abs())
    }

    pub fn to_i64(&self) -> Option<i64> {
        i64::try_from(&self.0).ok()
    }

    pub fn mul_i(&self, other: i64) -> Self {
        Self(&self.0 * Integer::from(other))
    }

    pub fn mul_add_i(&mut self, multiplier: i64, addend: &Self) {
        self.0 *= Integer::from(multiplier);
        self.0 += &addend.0;
    }

    pub fn pow(&self, exponent: usize) -> Self {
        Self((&self.0).pow(exponent as u64))
    }

    pub fn gcd(&self, other: &Self) -> Self {
        Self((&self.0).gcd(&other.0).into())
    }

    pub fn lcm(&self, other: &Self) -> Self {
        Self(
            self.0
                .unsigned_abs_ref()
                .lcm(other.0.unsigned_abs_ref())
                .into(),
        )
    }

    /// Quotient rounded toward zero, with a remainder of the dividend's sign.
    pub fn div_rem(&self, other: &Self) -> (Self, Self) {
        let (quotient, remainder) = (&self.0).div_rem(&other.0);
        (Self(quotient), Self(remainder))
    }

    /// Nonnegative residue modulo a positive machine integer.
    pub fn modulo(&self, p: u64) -> u64 {
        assert!(p > 0);
        u64::try_from(&(&self.0).mod_op(Integer::from(p))).expect("residue is less than p")
    }
}

impl From<i64> for Z {
    fn from(x: i64) -> Self {
        Self(x.into())
    }
}

impl FromStr for Z {
    type Err = String;

    fn from_str(x: &str) -> Result<Self, String> {
        let digits = x.strip_prefix('-').unwrap_or(x);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("invalid integer {x}"));
        }
        x.parse()
            .map(Self)
            .map_err(|_| format!("invalid integer {x}"))
    }
}

impl fmt::Display for Z {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl fmt::Debug for Z {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl Add for &Z {
    type Output = Z;
    fn add(self, other: Self) -> Z {
        Z(&self.0 + &other.0)
    }
}

impl Sub for &Z {
    type Output = Z;
    fn sub(self, other: Self) -> Z {
        Z(&self.0 - &other.0)
    }
}

impl Mul for &Z {
    type Output = Z;
    fn mul(self, other: Self) -> Z {
        Z(&self.0 * &other.0)
    }
}

impl Div for &Z {
    type Output = Z;
    fn div(self, other: Self) -> Z {
        Z(&self.0 / &other.0)
    }
}

impl Rem for &Z {
    type Output = Z;
    fn rem(self, other: Self) -> Z {
        Z(&self.0 % &other.0)
    }
}

impl Neg for &Z {
    type Output = Z;
    fn neg(self) -> Z {
        Z(-&self.0)
    }
}
