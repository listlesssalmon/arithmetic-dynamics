use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{
    fmt,
    ops::{Add, Div, Mul, Neg, Sub},
    str::FromStr,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Z(BigInt);
impl Z {
    pub fn zero() -> Self {
        Self(BigInt::ZERO)
    }
    pub fn sign(&self) -> i32 {
        if self.0 < BigInt::ZERO {
            -1
        } else if self.0 > BigInt::ZERO {
            1
        } else {
            0
        }
    }
    pub fn is_zero(&self) -> bool {
        self.0.is_zero()
    }
    pub fn abs(&self) -> Self {
        Self(self.0.abs())
    }
    pub fn to_i64(&self) -> Option<i64> {
        self.0.to_i64()
    }
    pub fn pow(&self, n: usize) -> Self {
        Self(self.0.pow(n as u32))
    }
    pub fn gcd(&self, b: &Self) -> Self {
        Self(self.0.gcd(&b.0))
    }
    pub fn lcm(&self, b: &Self) -> Self {
        Self(self.0.lcm(&b.0).abs())
    }
    pub fn div_rem(&self, b: &Self) -> (Self, Self) {
        let (q, r) = self.0.div_rem(&b.0);
        (Self(q), Self(r))
    }
    pub fn modulo(&self, p: u64) -> u64 {
        self.0.mod_floor(&BigInt::from(p)).to_u64().unwrap()
    }
    pub fn mul_i(&self, x: i64) -> Self {
        Self(&self.0 * x)
    }
    pub fn mul_add_i(&mut self, x: i64, a: &Self) {
        self.0 *= x;
        self.0 += &a.0;
    }
}
impl From<i64> for Z {
    fn from(x: i64) -> Self {
        Self(x.into())
    }
}
impl FromStr for Z {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        s.parse::<BigInt>()
            .map(Self)
            .map_err(|_| format!("invalid integer '{s}'"))
    }
}
impl fmt::Display for Z {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
macro_rules! zop { ($tr:ident,$fn:ident,$op:tt) => { impl $tr for &Z { type Output=Z; fn $fn(self,b:Self)->Z { Z(&self.0 $op &b.0) } } }; }
zop!(Add,add,+);
zop!(Sub,sub,-);
zop!(Mul,mul,*);
zop!(Div,div,/);
impl std::ops::Rem for &Z {
    type Output = Z;
    fn rem(self, b: Self) -> Z {
        Z(&self.0 % &b.0)
    }
}
impl Neg for &Z {
    type Output = Z;
    fn neg(self) -> Z {
        Z(-&self.0)
    }
}

/// Opaque, normalized rational. Denominators are always positive.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Q(BigRational);
impl Q {
    pub fn new(n: Z, d: Z) -> Self {
        assert!(!d.is_zero());
        Self(BigRational::new(n.0, d.0))
    }
    pub fn numerator(&self) -> Z {
        Z(self.0.numer().clone())
    }
    pub fn denominator(&self) -> Z {
        Z(self.0.denom().clone())
    }
    pub fn is_zero(&self) -> bool {
        self.0.is_zero()
    }
    pub fn sign(&self) -> i32 {
        if self.0 < BigRational::from_integer(BigInt::ZERO) {
            -1
        } else if self.0 > BigRational::from_integer(BigInt::ZERO) {
            1
        } else {
            0
        }
    }
    pub fn abs(&self) -> Self {
        Self(self.0.abs())
    }
    pub fn pow(&self, n: usize) -> Self {
        Self(BigRational::new(
            self.0.numer().pow(n as u32),
            self.0.denom().pow(n as u32),
        ))
    }
    pub fn is_integer(&self) -> bool {
        self.0.is_integer()
    }
    pub fn to_i64(&self) -> Option<i64> {
        if self.is_integer() {
            self.0.to_integer().to_i64()
        } else {
            None
        }
    }
    pub fn exact_nth_root(&self, n: usize) -> Option<Self> {
        if n == 0 || (self.sign() < 0 && n % 2 == 0) {
            return None;
        }
        let an = self.0.numer().magnitude().nth_root(n as u32);
        let ad = self.0.denom().magnitude().nth_root(n as u32);
        if an.pow(n as u32) != *self.0.numer().magnitude()
            || ad.pow(n as u32) != *self.0.denom().magnitude()
        {
            return None;
        }
        let mut num = BigInt::from(an);
        if self.sign() < 0 {
            num = -num;
        }
        Some(Self(BigRational::new(num, BigInt::from(ad))))
    }
}
impl From<i64> for Q {
    fn from(x: i64) -> Self {
        Self(BigRational::from_integer(x.into()))
    }
}
impl From<Z> for Q {
    fn from(x: Z) -> Self {
        Self(BigRational::from_integer(x.0))
    }
}
impl FromStr for Q {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let (a, b) = s.trim().split_once('/').unwrap_or((s.trim(), "1"));
        let d: Z = b.parse()?;
        if d.is_zero() {
            return Err("zero rational denominator".into());
        }
        Ok(Self::new(a.parse()?, d))
    }
}
impl fmt::Display for Q {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_integer() {
            write!(f, "{}", self.0.to_integer())
        } else {
            write!(f, "{}/{}", self.0.numer(), self.0.denom())
        }
    }
}
macro_rules! qop { ($tr:ident,$fn:ident,$op:tt) => { impl $tr for &Q { type Output=Q; fn $fn(self,b:Self)->Q { Q(&self.0 $op &b.0) } } }; }
qop!(Add,add,+);
qop!(Sub,sub,-);
qop!(Mul,mul,*);
qop!(Div,div,/);
impl Neg for &Q {
    type Output = Q;
    fn neg(self) -> Q {
        Q(-&self.0)
    }
}
impl Serialize for Q {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
impl<'de> Deserialize<'de> for Q {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn negative_semantics() {
        let a: Z = (-7).into();
        let b: Z = 3.into();
        let (q, r) = a.div_rem(&b);
        assert_eq!((q.to_string(), r.to_string()), ("-2".into(), "-1".into()));
        assert_eq!(a.modulo(3), 2);
        let q: Q = "2/-4".parse().unwrap();
        assert_eq!(q.to_string(), "-1/2");
    }
}
