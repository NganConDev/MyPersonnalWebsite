# Common-password blocklist (Feature 004 research R2, FR-019)

`common-passwords.txt` is derived from SecLists
`Passwords/Common-Credentials/Pwdb_top-100000.txt` at commit
`3075205c4515516f99ce22eddb2271a2ff4dd609` (MIT licence, `SECLISTS-LICENSE`).

Derivation: keep entries of 12 to 128 printable ASCII characters (shorter ones are already refused
by the length rule), lowercase them, sort and deduplicate. Checks compare the NFC-normalized,
lowercased candidate against this list.
