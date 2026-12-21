use crate::{Result, arithmetic::Q, polynomial::Polynomial, require};

#[derive(Clone, Debug, PartialEq)]
enum T {
    Num(String),
    X,
    Plus,
    Minus,
    Star,
    Slash,
    Pow,
    L,
    R,
    End,
}
fn lex(s: &str) -> Result<Vec<T>> {
    let b = s.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        match b[i] {
            b' ' | b'\t' | b'\n' => i += 1,
            b'x' | b'X' => {
                out.push(T::X);
                i += 1
            }
            b'+' => {
                out.push(T::Plus);
                i += 1
            }
            b'-' => {
                out.push(T::Minus);
                i += 1
            }
            b'*' => {
                out.push(T::Star);
                i += 1
            }
            b'/' => {
                out.push(T::Slash);
                i += 1
            }
            b'^' => {
                out.push(T::Pow);
                i += 1
            }
            b'(' => {
                out.push(T::L);
                i += 1
            }
            b')' => {
                out.push(T::R);
                i += 1
            }
            c if c.is_ascii_digit() => {
                let j = i;
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1
                }
                out.push(T::Num(s[j..i].into()))
            }
            c => return Err(format!("unsupported character '{}' at byte {i}", c as char)),
        }
    }
    out.push(T::End);
    Ok(out)
}
struct P {
    t: Vec<T>,
    i: usize,
}
impl P {
    fn peek(&self) -> &T {
        &self.t[self.i]
    }
    fn take(&mut self) -> T {
        let x = self.t[self.i].clone();
        self.i += 1;
        x
    }
    fn expr(&mut self) -> Result<Polynomial> {
        let mut p = self.term()?;
        loop {
            match self.peek() {
                T::Plus => {
                    self.take();
                    p = p.add(&self.term()?)
                }
                T::Minus => {
                    self.take();
                    p = p.sub(&self.term()?)
                }
                _ => break,
            }
        }
        Ok(p)
    }
    fn term(&mut self) -> Result<Polynomial> {
        let mut p = self.unary()?;
        loop {
            match self.peek() {
                T::Star => {
                    self.take();
                    p = p.mul(&self.unary()?)
                }
                T::Slash => {
                    self.take();
                    let d = self.unary()?;
                    require(
                        d.degree() == 0 && !d.leading().is_zero(),
                        "division is allowed only by a nonzero rational constant",
                    )?;
                    p = p.scale(&(&Q::from(1) / d.leading()))
                }
                T::Num(_) | T::X | T::L => p = p.mul(&self.unary()?),
                _ => break,
            }
        }
        Ok(p)
    }
    fn unary(&mut self) -> Result<Polynomial> {
        match self.peek() {
            T::Plus => {
                self.take();
                self.unary()
            }
            T::Minus => {
                self.take();
                Ok(self.unary()?.scale(&Q::from(-1)))
            }
            _ => self.power(),
        }
    }
    fn power(&mut self) -> Result<Polynomial> {
        let mut p = self.atom()?;
        if self.peek() == &T::Pow {
            self.take();
            let T::Num(n) = self.take() else {
                return Err("power must be a nonnegative integer".into());
            };
            let n = n.parse::<usize>().map_err(|_| "power is too large")?;
            p = p.pow(n)
        }
        Ok(p)
    }
    fn atom(&mut self) -> Result<Polynomial> {
        match self.take() {
            T::Num(n) => Ok(Polynomial::new(vec![n.parse()?])),
            T::X => Ok(Polynomial::x()),
            T::L => {
                let p = self.expr()?;
                require(self.take() == T::R, "missing closing parenthesis")?;
                Ok(p)
            }
            t => Err(format!("expected a number, x, or '(', found {t:?}")),
        }
    }
}
pub fn polynomial(s: &str) -> Result<Polynomial> {
    let mut p = P { t: lex(s)?, i: 0 };
    let f = p.expr()?;
    require(p.peek() == &T::End, "unexpected trailing input")?;
    Ok(f)
}
pub fn rational(s: &str) -> Result<Q> {
    s.parse()
}
pub fn list(s: &str) -> Result<Vec<Q>> {
    s.split(',')
        .map(|x| {
            require(!x.trim().is_empty(), "empty rational-list entry")?;
            rational(x)
        })
        .collect()
}
pub fn polynomial_input(s: &str) -> Result<Polynomial> {
    if let Some(v) = s.strip_prefix("coeff:") {
        Ok(Polynomial::new(list(v)?))
    } else {
        polynomial(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expressions() {
        assert_eq!(
            polynomial("(x^5 - 125x^3 + 3004x)/720")
                .unwrap()
                .to_string(),
            "(x^5 - 125*x^3 + 3004*x)/720"
        );
        assert!(polynomial("x/(x+1)").is_err());
        assert!(polynomial("x^-2").is_err());
        assert!(polynomial("x**2").is_err());
    }
}
