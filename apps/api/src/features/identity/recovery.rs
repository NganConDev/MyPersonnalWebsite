//! Recovery codes (research R8; FR-020–FR-023): ten `XXXX-XXXX-XXXX-XXXX-XXXX` codes in Crockford
//! base32. The first four characters are a public lookup (data-model.md `recovery_codes.lookup`);
//! the other sixteen are an 80-bit secret stored only as an Argon2id hash
//! (`recovery_codes.secret_hash`). Redemption is single-use through `recovery_codes.used_at`.

use std::fmt;

use crate::core::random::{self, RandomError};

pub const CODES_PER_BATCH: usize = 10;
pub const LOOKUP_CHARS: usize = 4;
pub const SECRET_CHARS: usize = 16;
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A freshly generated code. Shown once; never logged.
pub struct NewCode {
    pub lookup: String,
    secret: String,
}

impl NewCode {
    /// Random lookup and secret, each character from 5 random bits.
    pub fn generate() -> Result<Self, RandomError> {
        // 20 bytes of randomness; each character takes the low 5 bits of one byte, so every
        // character is uniform over the 32-symbol alphabet.
        let bytes = random::bytes::<20>()?;
        let chars: String = bytes
            .iter()
            .map(|b| char::from(ALPHABET[usize::from(b & 31)]))
            .collect();
        Ok(Self {
            lookup: chars[..LOOKUP_CHARS].to_owned(),
            secret: chars[LOOKUP_CHARS..].to_owned(),
        })
    }

    /// The 16-character secret, hashed before storage.
    pub fn secret(&self) -> &str {
        &self.secret
    }

    /// `XXXX-XXXX-XXXX-XXXX-XXXX`, for the owner's eyes only.
    pub fn display(&self) -> String {
        let all = format!("{}{}", self.lookup, self.secret);
        all.as_bytes()
            .chunks(4)
            .map(|c| String::from_utf8_lossy(c).into_owned())
            .collect::<Vec<_>>()
            .join("-")
    }
}

impl fmt::Debug for NewCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NewCode({}, ***)", self.lookup)
    }
}

/// A presented code split into lookup and secret. Case, hyphens and spaces are ignored, and the
/// Crockford aliases are folded (`O`→`0`, `I`/`L`→`1`).
#[derive(PartialEq, Eq)]
pub struct Presented {
    pub lookup: String,
    pub secret: String,
}

impl fmt::Debug for Presented {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Presented({}, ***)", self.lookup)
    }
}

pub fn parse(input: &str) -> Option<Presented> {
    if input.len() > 64 {
        return None;
    }
    let mut chars = String::with_capacity(LOOKUP_CHARS + SECRET_CHARS);
    for c in input.chars() {
        let c = match c.to_ascii_uppercase() {
            '-' | ' ' => continue,
            'O' => '0',
            'I' | 'L' => '1',
            c if c.is_ascii() && ALPHABET.contains(&(c as u8)) => c,
            _ => return None,
        };
        chars.push(c);
    }
    (chars.len() == LOOKUP_CHARS + SECRET_CHARS).then(|| Presented {
        lookup: chars[..LOOKUP_CHARS].to_owned(),
        secret: chars[LOOKUP_CHARS..].to_owned(),
    })
}

/// A batch with distinct lookups (a lookup is unique among unused codes).
pub fn generate_batch() -> Result<Vec<NewCode>, RandomError> {
    let mut codes: Vec<NewCode> = Vec::with_capacity(CODES_PER_BATCH);
    while codes.len() < CODES_PER_BATCH {
        let code = NewCode::generate()?;
        if codes.iter().all(|c| c.lookup != code.lookup) {
            codes.push(code);
        }
    }
    Ok(codes)
}

/// Replaces the owner's whole batch (R8) in the caller's transaction: the earlier codes are
/// deleted and the new ones inserted with their Argon2id hashes.
pub async fn replace_batch(
    tx: &mut sqlx::PgConnection,
    owner_id: uuid::Uuid,
    hashed: &[(String, String)],
) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM recovery_codes WHERE owner_id = $1", owner_id)
        .execute(&mut *tx)
        .await?;
    let batch = uuid::Uuid::new_v4();
    for (lookup, hash) in hashed {
        sqlx::query!(
            r#"INSERT INTO recovery_codes (id, owner_id, lookup, secret_hash, batch_id, created_at)
               VALUES ($1, $2, $3, $4, $5, now())"#,
            uuid::Uuid::new_v4(),
            owner_id,
            lookup,
            hash,
            batch,
        )
        .execute(&mut *tx)
        .await?;
    }
    Ok(())
}

/// An unused code found by its public lookup: the row and its Argon2id hash.
pub struct Candidate {
    pub id: uuid::Uuid,
    pub secret_hash: String,
}

impl fmt::Debug for Candidate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Candidate({})", self.id)
    }
}

/// The owner's unused code with this lookup (DM `recovery_codes.lookup`), if any.
pub async fn find_unused(
    pool: &sqlx::PgPool,
    owner_id: uuid::Uuid,
    lookup: &str,
) -> Result<Option<Candidate>, sqlx::Error> {
    sqlx::query_as!(
        Candidate,
        r#"SELECT id, secret_hash FROM recovery_codes
           WHERE owner_id = $1 AND lookup = $2 AND used_at IS NULL"#,
        owner_id,
        lookup,
    )
    .fetch_optional(pool)
    .await
}

/// Redeems a code once (DM `recovery_codes.used_at`): a conditional update, so of two
/// concurrent redemptions exactly one changes the row.
pub async fn mark_used<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    id: uuid::Uuid,
) -> Result<bool, sqlx::Error> {
    let done = sqlx::query!(
        "UPDATE recovery_codes SET used_at = now() WHERE id = $1 AND used_at IS NULL",
        id
    )
    .execute(executor)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// How many of the owner's codes are still unused.
pub async fn remaining<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    owner_id: uuid::Uuid,
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM recovery_codes WHERE owner_id = $1 AND used_at IS NULL"#,
        owner_id
    )
    .fetch_one(executor)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_has_ten_well_formed_distinct_codes() {
        let batch = generate_batch().unwrap();
        assert_eq!(batch.len(), 10);
        let mut lookups: Vec<_> = batch.iter().map(|c| c.lookup.clone()).collect();
        lookups.sort();
        lookups.dedup();
        assert_eq!(lookups.len(), 10);
        for code in &batch {
            let shown = code.display();
            assert_eq!(shown.len(), 24);
            assert_eq!(shown.matches('-').count(), 4);
            assert!(shown.bytes().all(|b| b == b'-' || ALPHABET.contains(&b)));
            assert_eq!(code.secret().len(), 16);
            assert!(!format!("{code:?}").contains(code.secret()));
        }
    }

    #[test]
    fn codes_are_20_characters_with_an_80_bit_secret() {
        // log2(32) = 5 bits a character; the 4-character lookup is public and not counted.
        assert_eq!(ALPHABET.len(), 32);
        assert_eq!(LOOKUP_CHARS + SECRET_CHARS, 20);
        assert_eq!(SECRET_CHARS * 5, 80);
        let distinct: std::collections::HashSet<u8> = ALPHABET.iter().copied().collect();
        assert_eq!(distinct.len(), 32, "no repeated symbol");
        for &forbidden in b"ILOU" {
            assert!(
                !ALPHABET.contains(&forbidden),
                "Crockford excludes {}",
                forbidden as char
            );
        }
    }

    #[test]
    fn parsing_folds_case_separators_and_aliases() {
        let code = NewCode::generate().unwrap();
        let shown = code.display();
        let p = parse(&shown).unwrap();
        assert_eq!(
            (p.lookup.as_str(), p.secret.as_str()),
            (code.lookup.as_str(), code.secret())
        );
        assert_eq!(parse(&shown.to_lowercase()), Some(p));
        let spaced = shown.replace('-', " ");
        assert!(parse(&spaced).is_some());
        assert_eq!(
            parse("oiL0-0000-0000-0000-0000").unwrap().lookup,
            "0110",
            "Crockford aliases"
        );
    }

    #[test]
    fn parsing_refuses_wrong_lengths_and_symbols() {
        for bad in [
            "",
            "ABCD-EFGH-JKMN-PQRS-TVW",
            "ABCD-EFGH-JKMN-PQRS-TVWXY",
            "ABCD-EFGH-JKMN-PQRS-TVWU",
            "ABCD-EFGH-JKMN-PQRS-TVW!",
            &"A".repeat(65),
        ] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn characters_are_spread_over_the_whole_alphabet() {
        let mut seen = [false; 32];
        for _ in 0..200 {
            for b in NewCode::generate().unwrap().display().bytes() {
                if let Some(i) = ALPHABET.iter().position(|a| *a == b) {
                    seen[i] = true;
                }
            }
        }
        assert!(seen.iter().all(|s| *s));
    }
}
