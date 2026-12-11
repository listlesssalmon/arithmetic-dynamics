//! Exact integers and reduced rationals shared by the search algorithms.
use std::{
    cmp::Ordering,
    fmt,
    ops::{Add, Div, Mul, Neg, Sub},
    str::FromStr,
};

mod malachite;
pub use malachite::Z;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Q {
    pub n: Z,
    pub d: Z,
}
impl Q {
    pub fn new(mut n: Z, mut d: Z) -> Self {
        assert!(!d.is_zero(), "zero denominator");
        if d.sign() < 0 {
            n = -&n;
            d = -&d;
        }
        let g = n.gcd(&d);
        Self {
            n: &n / &g,
            d: &d / &g,
        }
    }
    pub fn is_zero(&self) -> bool {
        self.n.is_zero()
    }
    pub fn pow(&self, k: usize) -> Self {
        Self {
            n: self.n.pow(k),
            d: self.d.pow(k),
        }
    }
}
impl From<i64> for Q {
    fn from(x: i64) -> Self {
        Self {
            n: Z::from(x),
            d: Z::from(1),
        }
    }
}
impl FromStr for Q {
    type Err = String;
    fn from_str(x: &str) -> Result<Self, String> {
        let (a, b) = x.split_once('/').unwrap_or((x, "1"));
        let d: Z = b.parse()?;
        if d.is_zero() {
            return Err(format!("zero denominator in {x}"));
        }
        Ok(Self::new(a.parse()?, d))
    }
}
impl fmt::Display for Q {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.d.to_i64() == Some(1) {
            write!(f, "{}", self.n)
        } else {
            write!(f, "{}/{}", self.n, self.d)
        }
    }
}
impl PartialOrd for Q {
    fn partial_cmp(&self, b: &Self) -> Option<Ordering> {
        Some(self.cmp(b))
    }
}
impl Ord for Q {
    fn cmp(&self, b: &Self) -> Ordering {
        (&self.n * &b.d).cmp(&(&b.n * &self.d))
    }
}
impl Add for &Q {
    type Output = Q;
    fn add(self, b: Self) -> Q {
        Q::new(&(&self.n * &b.d) + &(&b.n * &self.d), &self.d * &b.d)
    }
}
impl Sub for &Q {
    type Output = Q;
    fn sub(self, b: Self) -> Q {
        Q::new(&(&self.n * &b.d) - &(&b.n * &self.d), &self.d * &b.d)
    }
}
impl Mul for &Q {
    type Output = Q;
    fn mul(self, b: Self) -> Q {
        Q::new(&self.n * &b.n, &self.d * &b.d)
    }
}
impl Div for &Q {
    type Output = Q;
    fn div(self, b: Self) -> Q {
        Q::new(&self.n * &b.d, &self.d * &b.n)
    }
}
impl Neg for &Q {
    type Output = Q;
    fn neg(self) -> Q {
        Q {
            n: -&self.n,
            d: self.d.clone(),
        }
    }
}
