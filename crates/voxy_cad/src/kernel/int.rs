//! Signed integers of up to 1024 bits, enough for every test of the kernel.

const WORDS: usize = 16;

/// Sign and magnitude. Only the first `len` words are in use and the last of
/// them is not zero.
#[derive(Clone, Copy, Debug)]
pub struct Int {
    words: [u64; WORDS],
    len: usize,
    negative: bool,
}

impl Int {
    pub const ZERO: Self = Self {
        words: [0; WORDS],
        len: 0,
        negative: false,
    };

    pub fn sign(&self) -> i32 {
        match (self.len, self.negative) {
            (0, _) => 0,
            (_, true) => -1,
            _ => 1,
        }
    }

    fn set_word(&mut self, at: usize, word: u64) {
        assert!(at < WORDS, "a CAD number needs more than 1024 bits");
        self.words[at] = word;
    }

    fn compare_size(&self, other: &Self) -> std::cmp::Ordering {
        self.len.cmp(&other.len).then_with(|| {
            let (a, b) = (&self.words[..self.len], &other.words[..self.len]);
            a.iter().rev().cmp(b.iter().rev())
        })
    }

    fn add_size(&self, other: &Self) -> Self {
        let (long, short) = if self.len >= other.len {
            (self, other)
        } else {
            (other, self)
        };
        let mut sum = *long;
        let mut carry = false;
        for at in 0..long.len {
            let extra = if at < short.len { short.words[at] } else { 0 };
            let (word, over) = long.words[at].overflowing_add(extra);
            let (word, again) = word.overflowing_add(u64::from(carry));
            sum.words[at] = word;
            carry = over || again;
        }
        if carry {
            sum.set_word(long.len, 1);
            sum.len += 1;
        }
        sum
    }

    /// `self` must be at least as large as `other`.
    fn subtract_size(&self, other: &Self) -> Self {
        let mut rest = *self;
        let mut borrow = false;
        for at in 0..self.len {
            let less = if at < other.len { other.words[at] } else { 0 };
            let (word, under) = self.words[at].overflowing_sub(less);
            let (word, again) = word.overflowing_sub(u64::from(borrow));
            rest.words[at] = word;
            borrow = under || again;
        }
        while rest.len > 0 && rest.words[rest.len - 1] == 0 {
            rest.len -= 1;
        }
        rest
    }

    /// The leading digits and a power of two, up to a relative error of a few
    /// units in the last place.
    fn parts(&self) -> (f64, i32) {
        let first = self.len.saturating_sub(3);
        let size = self.words[first..self.len]
            .iter()
            .rev()
            .fold(0.0, |sum, word| sum * 2f64.powi(64) + *word as f64);
        let size = if self.negative { -size } else { size };
        (size, 64 * first as i32)
    }

    /// `self / other` without leaving the range of `f64` on the way.
    pub fn ratio(&self, other: &Self) -> f64 {
        let ((a, a_exponent), (b, b_exponent)) = (self.parts(), other.parts());
        a / b * 2f64.powi(a_exponent - b_exponent)
    }
}

impl From<i128> for Int {
    fn from(value: i128) -> Self {
        let size = value.unsigned_abs();
        let mut int = Self::ZERO;
        int.words[0] = size as u64;
        int.words[1] = (size >> 64) as u64;
        int.len = if int.words[1] != 0 {
            2
        } else {
            usize::from(int.words[0] != 0)
        };
        int.negative = value < 0;
        int
    }
}

impl From<i64> for Int {
    fn from(value: i64) -> Self {
        Self::from(i128::from(value))
    }
}

impl std::ops::Neg for Int {
    type Output = Self;
    fn neg(mut self) -> Self {
        self.negative = !self.negative;
        self
    }
}

impl std::ops::Add for Int {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        if self.len == 0 {
            return other;
        }
        if other.len == 0 {
            return self;
        }
        let mut sum;
        if self.negative == other.negative {
            sum = self.add_size(&other);
            sum.negative = self.negative;
        } else if self.compare_size(&other).is_ge() {
            sum = self.subtract_size(&other);
            sum.negative = self.negative;
        } else {
            sum = other.subtract_size(&self);
            sum.negative = other.negative;
        }
        sum
    }
}

impl std::ops::Sub for Int {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        self + -other
    }
}

impl std::ops::Mul for Int {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        if self.len == 0 || other.len == 0 {
            return Self::ZERO;
        }
        let mut product = Self::ZERO;
        for a in 0..self.len {
            let mut carry = 0u128;
            for b in 0..other.len {
                let at = a + b;
                assert!(at < WORDS, "a CAD number needs more than 1024 bits");
                carry += u128::from(self.words[a]) * u128::from(other.words[b])
                    + u128::from(product.words[at]);
                product.words[at] = carry as u64;
                carry >>= 64;
            }
            if carry != 0 {
                product.set_word(a + other.len, carry as u64);
            }
        }
        product.len = (self.len + other.len).min(WORDS);
        while product.words[product.len - 1] == 0 {
            product.len -= 1;
        }
        product.negative = self.negative != other.negative;
        product
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agrees_with_native_integers() {
        let values = [
            0i128,
            1,
            -1,
            7,
            -9_223_372_036_854_775_809,
            18_446_744_073_709_551_616,
            i128::from(u64::MAX),
            -170_141_183_460_469,
        ];
        for a in values {
            for b in values {
                let same = |x: Int, y: i128| (x - Int::from(y)).sign() == 0;
                assert!(same(Int::from(a) + Int::from(b), a + b), "{a} + {b}");
                assert!(same(Int::from(a) - Int::from(b), a - b), "{a} - {b}");
                if let Some(product) = a.checked_mul(b) {
                    assert!(same(Int::from(a) * Int::from(b), product), "{a} * {b}");
                }
                assert_eq!(
                    (Int::from(a) - Int::from(b)).sign(),
                    a.cmp(&b) as i32,
                    "{a} ? {b}"
                );
            }
        }
    }

    #[test]
    fn large_products_keep_every_bit() {
        // (x + 1)(x - 1) = x² - 1 with x of about 400 bits.
        let x = (0..9).fold(Int::from(3i64), |x, _| {
            x * Int::from(0x1234_5678_9abc_i64) + Int::from(1i64)
        });
        let one = Int::from(1i64);
        assert_eq!(((x + one) * (x - one) - (x * x - one)).sign(), 0);
        assert_eq!(((x + one) * (x - one) - x * x).sign(), -1);
        assert!(((x * x).ratio(&x) / x.ratio(&one) - 1.0).abs() < 1e-12);
    }
}
