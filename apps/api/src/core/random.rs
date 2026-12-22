//! Secret randomness from the operating system (Feature 004 R3, R5, R8). There is no fallback:
//! if the OS source fails, the operation fails.

use rand::TryRng;
use rand::rngs::SysRng;

#[derive(Debug, thiserror::Error)]
#[error("operating system random source unavailable")]
pub struct RandomError;

/// `N` bytes from the OS random source.
pub fn bytes<const N: usize>() -> Result<[u8; N], RandomError> {
    let mut out = [0u8; N];
    SysRng.try_fill_bytes(&mut out).map_err(|_| RandomError)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn draws_distinct_values() {
        let a = super::bytes::<32>().unwrap();
        let b = super::bytes::<32>().unwrap();
        assert_ne!(a, b);
        assert_ne!(a, [0u8; 32]);
    }
}
