//! The build provenance of a release exe: "Update now" installs nothing this module does not accept.
//!
//! A release's `rexplorer-<version>.sigstore.json` is the Sigstore bundle its workflow made: a statement naming the
//! release's files and their SHA-256, signed with a key whose ten-minute certificate Sigstore's CA (Fulcio) issued to
//! that workflow run, and an entry in Sigstore's public log (Rekor) of that signature. `verify` accepts an exe only
//! when all of it holds for `.github/workflows/release.yml` of this repository at the tag `v<version>`, with nothing
//! but the two keys pinned below, the bundle and Windows' own crypto: no request, no certificate store, and never
//! this PC's clock (the log's signed time stands in for it).
//!
//! It only ever refuses. There is no override and no weaker path: a bundle that is missing, too long, unreadable or
//! not provable installs nothing. The pinned keys are Sigstore's, not this project's: when Sigstore replaces one
//! (the intermediate expires 2031-10-05), installed copies stop updating themselves and need one manual download.
//!
//! Left out on purpose: the certificate-transparency timestamp inside the certificate (SECURITY.md says what that
//! leaves open), and anything online.
//!
//! Untrusted bytes are read by Windows' parsers, not by code here: JSON by `Windows.Data.Json`, certificates and
//! signatures by CryptoAPI, base64 by `CryptStringToBinary`.

use std::ffi::c_void;

use windows::Data::Json::{JsonArray, JsonObject};
use windows::Win32::Foundation::{FILETIME, HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::*;
use windows::core::HSTRING;

use crate::update::sha256;

/// Why a bundle does not prove the exe, named after the first check that failed (they run in this order).
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Reject {
    /// Over `MAX_BUNDLE`, not the JSON of a v0.3 bundle, or not exactly one DSSE signature and one `dsse` 0.0.1 entry
    /// of the pinned log.
    Shape,
    /// The log's signed entry timestamp does not verify with the pinned Rekor key.
    Time,
    /// The certificate is not signed by the pinned Fulcio intermediate, or the logged time is outside its validity
    /// or the intermediate's.
    Certificate,
    /// The certificate was issued to something other than this repository's release workflow at `v<version>`.
    Identity,
    /// The statement's signature does not verify with the certificate's key.
    Signature,
    /// The log entry is of another statement, signature or certificate.
    LogEntry,
    /// The entry is not proven to be in the log: the inclusion proof or the checkpoint's signature fails.
    Inclusion,
    /// The statement does not name this exe exactly once with this SHA-256.
    Subject,
}

/// A bundle of one release is under 12 KiB.
pub const MAX_BUNDLE: usize = 256 << 10;
/// Fulcio's intermediate CA since 2022-04-13 (valid to 2031-10-05), from `gh attestation trusted-root`: a bundle
/// carries only the leaf it signed. DER SHA-256 15d795348226b4649f750f5802592c393bee7cc53c3b86982175b7ad087efe47.
const FULCIO: &[u8] = include_bytes!("attest/fulcio-intermediate.der");
/// Rekor's public key (ECDSA P-256, SubjectPublicKeyInfo), from the same trusted root.
const REKOR_KEY: &[u8] = include_bytes!("attest/rekor.pub.der");
/// The log's id: the SHA-256 of `REKOR_KEY`, as the signed entry timestamp spells it. Its first 4 bytes mark the
/// log's signature on a checkpoint.
const LOG_ID: &str = "c0d23d6ad406973f9559f3ba2d1ca01f84147d8ffc5b8445c224f98b9591801d";
/// The first line of the log's checkpoints, before the tree's number (a new one about once a year).
const ORIGIN: &str = "rekor.sigstore.dev - ";
const MEDIA_TYPE: &str = "application/vnd.dev.sigstore.bundle.v0.3+json";
const PAYLOAD_TYPE: &str = "application/vnd.in-toto+json";
const STATEMENT: &str = "https://in-toto.io/Statement/v1";
const REPOSITORY: &str = "https://github.com/CodingDiego/rexplorer";
const WORKFLOW: &str = ".github/workflows/release.yml";
const TOKEN_ISSUER: &str = "https://token.actions.githubusercontent.com";
/// The numeric ids GitHub gives the repository and its owner: a renamed or re-registered name has other ids.
const REPOSITORY_ID: &str = "1412914627";
const OWNER_ID: &str = "98249751";
/// Fulcio's extensions (1.3.6.1.4.1.57264.1.N), each a DER UTF8String.
const FULCIO_OID: &str = "1.3.6.1.4.1.57264.1.";

/// Ok only when `bundle` proves that the exe with `exe_sha256` is `rexplorer-<version>-<arch>.exe` as this
/// repository's release workflow built it at the tag `v<version>`. Asks nothing of the network; safe on any thread.
pub fn verify(bundle: &[u8], exe_sha256: &[u8; 32], version: [u32; 3], arch: &str) -> Result<(), Reject> {
    let b = Bundle::read(bundle).ok_or(Reject::Shape)?;
    // First, because every later check of a time relies on it: the log's own word for when it saw the signature.
    let rekor = rekor_key().ok_or(Reject::Time)?;
    let logged = format!(r#"{{"body":"{}","integratedTime":{},"logID":"{LOG_ID}","logIndex":{}}}"#, b.body_b64, b.time, b.index);
    if !ecdsa(&rekor, logged.as_bytes(), &b.timestamp) {
        return Err(Reject::Time);
    }
    let leaf = certificate(&b.leaf, b.time).ok_or(Reject::Certificate)?;
    if !identity(&leaf.extensions(), version) {
        return Err(Reject::Identity);
    }
    if !leaf.key().is_some_and(|k| ecdsa(&k, &pae(PAYLOAD_TYPE, &b.payload), &b.signature)) {
        return Err(Reject::Signature);
    }
    if !entry_matches(&b.body, &b.payload, &b.signature, &b.leaf) {
        return Err(Reject::LogEntry);
    }
    if !included(&b, &rekor) {
        return Err(Reject::Inclusion);
    }
    let name = format!("rexplorer-{}.{}.{}-{arch}.exe", version[0], version[1], version[2]);
    if !names(&b.payload, &name, exe_sha256) {
        return Err(Reject::Subject);
    }
    Ok(())
}

/// Any bytes as a bundle: no panic, and nothing proves an exe whose SHA-256 is all zeros.
#[cfg(any(test, fuzzing))]
pub fn fuzz_check(bundle: &[u8]) {
    assert!(verify(bundle, &[0; 32], [1, 4, 1], "x64").is_err(), "{bundle:?}");
}

/// What `verify` reads from a bundle, decoded; nothing in it is trusted yet.
struct Bundle {
    /// The in-toto statement.
    payload: Vec<u8>,
    /// Its DSSE signature, DER.
    signature: Vec<u8>,
    /// The signing certificate, DER.
    leaf: Vec<u8>,
    /// The log entry, as the bundle spells it (the timestamp signs this base64 text) and decoded.
    body_b64: String,
    body: Vec<u8>,
    /// When the log took the entry (Unix seconds) and its number in the whole log.
    time: u64,
    index: u64,
    /// The signed entry timestamp, DER.
    timestamp: Vec<u8>,
    /// The inclusion proof: the entry's number in its tree, the tree's size and root, and the hashes up to it.
    leaf_index: u64,
    tree_size: u64,
    root: [u8; 32],
    hashes: Vec<[u8; 32]>,
    /// The log's signed note of that tree's size and root.
    checkpoint: String,
}

impl Bundle {
    fn read(bytes: &[u8]) -> Option<Bundle> {
        if bytes.len() > MAX_BUNDLE {
            return None;
        }
        let b = parse(bytes)?;
        if text(&b, "mediaType")? != MEDIA_TYPE {
            return None;
        }
        let envelope = object(&b, "dsseEnvelope")?;
        if text(&envelope, "payloadType")? != PAYLOAD_TYPE {
            return None;
        }
        let material = object(&b, "verificationMaterial")?;
        let entry = only(&array(&material, "tlogEntries")?)?;
        let kind = object(&entry, "kindVersion")?;
        if text(&kind, "kind")? != "dsse" || text(&kind, "version")? != "0.0.1" {
            return None;
        }
        if hex(&base64(&text(&object(&entry, "logId")?, "keyId")?)?) != LOG_ID {
            return None;
        }
        let proof = object(&entry, "inclusionProof")?;
        let hashes = array(&proof, "hashes")?;
        let hashes = (0..hashes.Size().ok()?).map(|i| hash32(&hashes.GetStringAt(i).ok()?.to_string())).collect::<Option<_>>()?;
        let body_b64 = text(&entry, "canonicalizedBody")?;
        Some(Bundle {
            payload: base64(&text(&envelope, "payload")?)?,
            signature: base64(&text(&only(&array(&envelope, "signatures")?)?, "sig")?)?,
            leaf: base64(&text(&object(&material, "certificate")?, "rawBytes")?)?,
            body: base64(&body_b64)?,
            body_b64,
            time: number(&text(&entry, "integratedTime")?)?,
            index: number(&text(&entry, "logIndex")?)?,
            timestamp: base64(&text(&object(&entry, "inclusionPromise")?, "signedEntryTimestamp")?)?,
            leaf_index: number(&text(&proof, "logIndex")?)?,
            tree_size: number(&text(&proof, "treeSize")?)?,
            root: hash32(&text(&proof, "rootHash")?)?,
            hashes,
            checkpoint: text(&object(&proof, "checkpoint")?, "envelope")?,
        })
    }
}

/// `bytes` as a JSON object, by Windows.Data.Json. windows-core joins the multithreaded apartment when the thread
/// has no COM yet (the update's worker), so this needs no `ComInit`.
fn parse(bytes: &[u8]) -> Option<JsonObject> {
    JsonObject::Parse(&HSTRING::from(std::str::from_utf8(bytes).ok()?)).ok()
}

fn object(o: &JsonObject, key: &str) -> Option<JsonObject> {
    o.GetNamedObject(&HSTRING::from(key)).ok()
}

fn array(o: &JsonObject, key: &str) -> Option<JsonArray> {
    o.GetNamedArray(&HSTRING::from(key)).ok()
}

fn text(o: &JsonObject, key: &str) -> Option<String> {
    o.GetNamedString(&HSTRING::from(key)).ok().map(|s| s.to_string())
}

/// The one object of an array that must hold exactly one: with two, which one counts would be a guess.
fn only(a: &JsonArray) -> Option<JsonObject> {
    (a.Size().ok()? == 1).then(|| a.GetObjectAt(0).ok())?
}

/// A whole number as the bundle writes it, a string of digits. No sign, no leading zero: the timestamp signs the
/// number, and only one spelling of it reads back as itself.
fn number(s: &str) -> Option<u64> {
    (s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0'))).then(|| s.parse().ok())?
}

/// Standard base64, padded, nothing else: CryptStringToBinary alone would skip white space, and one of these
/// strings goes into the signed text as it is.
fn base64(s: &str) -> Option<Vec<u8>> {
    let alphabet = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=');
    if s.is_empty() || !s.len().is_multiple_of(4) || !s.bytes().all(alphabet) {
        return None;
    }
    decode(s.as_bytes(), CRYPT_STRING(CRYPT_STRING_BASE64.0 | CRYPT_STRING_STRICT.0))
}

fn decode(s: &[u8], how: CRYPT_STRING) -> Option<Vec<u8>> {
    let mut n = 0u32;
    // SAFETY: the first call asks for the size, the second fills a buffer of that size.
    unsafe {
        CryptStringToBinaryA(s, how, None, &mut n, None, None).ok()?;
        let mut out = vec![0u8; n as usize];
        CryptStringToBinaryA(s, how, Some(out.as_mut_ptr()), &mut n, None, None).ok()?;
        out.truncate(n as usize);
        Some(out)
    }
}

fn hash32(b64: &str) -> Option<[u8; 32]> {
    base64(b64)?.try_into().ok()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A public key CNG verifies with.
struct Key(BCRYPT_KEY_HANDLE);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the handle came from CryptImportPublicKeyInfoEx2 and is destroyed once.
        unsafe {
            let _ = BCryptDestroyKey(self.0);
        }
    }
}

/// # Safety
/// `info` points to a CERT_PUBLIC_KEY_INFO that CryptoAPI decoded and that is still alive.
unsafe fn import(info: *const CERT_PUBLIC_KEY_INFO) -> Option<Key> {
    let mut key = BCRYPT_KEY_HANDLE::default();
    unsafe { CryptImportPublicKeyInfoEx2(X509_ASN_ENCODING, info, CRYPT_IMPORT_PUBLIC_KEY_FLAGS(0), None, &mut key) }.ok()?;
    Some(Key(key))
}

/// A structure CryptDecodeObjectEx allocated.
struct Decoded(*mut c_void);

impl Drop for Decoded {
    fn drop(&mut self) {
        // SAFETY: allocated by CryptDecodeObjectEx with CRYPT_DECODE_ALLOC_FLAG, which uses LocalAlloc.
        unsafe {
            let _ = LocalFree(Some(HLOCAL(self.0)));
        }
    }
}

fn decode_object(kind: windows::core::PCSTR, der: &[u8]) -> Option<Decoded> {
    let (mut out, mut len) = (std::ptr::null_mut::<c_void>(), 0u32);
    // SAFETY: with CRYPT_DECODE_ALLOC_FLAG the function writes the address of its allocation into `out`.
    unsafe { CryptDecodeObjectEx(X509_ASN_ENCODING, kind, der, CRYPT_DECODE_ALLOC_FLAG, None, Some((&raw mut out).cast()), &mut len) }.ok()?;
    (!out.is_null()).then_some(Decoded(out))
}

fn rekor_key() -> Option<Key> {
    let info = decode_object(X509_PUBLIC_KEY_INFO, REKOR_KEY)?;
    // SAFETY: `info` holds the CERT_PUBLIC_KEY_INFO just decoded.
    unsafe { import(info.0.cast()) }
}

/// A DER ECDSA signature as CNG takes one for P-256: r and s, 32 bytes each, big-endian.
fn raw_signature(der: &[u8]) -> Option<[u8; 64]> {
    let sig = decode_object(X509_ECC_SIGNATURE, der)?;
    // SAFETY: `sig` holds the CERT_ECC_SIGNATURE just decoded; its blobs point into the same allocation.
    let sig = unsafe { &*sig.0.cast::<CERT_ECC_SIGNATURE>() };
    let mut out = [0u8; 64];
    for (blob, half) in [&sig.r, &sig.s].into_iter().zip(out.as_chunks_mut::<32>().0) {
        if blob.pbData.is_null() {
            return None;
        }
        // SAFETY: CryptoAPI filled the blob: `cbData` bytes at `pbData`.
        let le = unsafe { std::slice::from_raw_parts(blob.pbData, blob.cbData as usize) };
        // CryptoAPI hands integers out little-endian, zero bytes on top included.
        let le = &le[..le.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1)];
        for (i, b) in le.iter().enumerate() {
            *half.get_mut(31usize.checked_sub(i)?)? = *b;
        }
    }
    Some(out)
}

/// Whether `signature` (DER) is `key`'s ECDSA signature over the SHA-256 of `message`.
fn ecdsa(key: &Key, message: &[u8], signature: &[u8]) -> bool {
    let (Some(hash), Some(sig)) = (sha256(message), raw_signature(signature)) else { return false };
    // SAFETY: a live key handle and two slices.
    unsafe { BCryptVerifySignature(key.0, None, &hash, &sig, BCRYPT_FLAGS(0)) }.is_ok()
}

/// A certificate CryptoAPI decoded.
struct Cert(*const CERT_CONTEXT);

impl Drop for Cert {
    fn drop(&mut self) {
        // SAFETY: created by CertCreateCertificateContext and freed once.
        unsafe {
            let _ = CertFreeCertificateContext(Some(self.0));
        }
    }
}

impl Cert {
    fn new(der: &[u8]) -> Option<Cert> {
        // SAFETY: the context copies `der`.
        let c = unsafe { CertCreateCertificateContext(X509_ASN_ENCODING, der) };
        (!c.is_null()).then_some(Cert(c))
    }

    fn info(&self) -> &CERT_INFO {
        // SAFETY: a context always carries its decoded CERT_INFO, alive as long as the context.
        unsafe { &*(*self.0).pCertInfo }
    }

    /// Valid at `time` (Unix seconds), by CryptoAPI's own comparison; never at "now".
    fn valid_at(&self, time: u64) -> bool {
        let Some(ticks) = time.checked_add(11_644_473_600).and_then(|s| s.checked_mul(10_000_000)) else { return false };
        let at = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
        // SAFETY: a live CERT_INFO and a FILETIME on the stack.
        unsafe { CertVerifyTimeValidity(Some(&at), self.info()) == 0 }
    }

    /// Every extension: its object id and its value's bytes.
    fn extensions(&self) -> Vec<(String, Vec<u8>)> {
        let info = self.info();
        if info.rgExtension.is_null() {
            return Vec::new();
        }
        // SAFETY: CryptoAPI filled `cExtension` entries at `rgExtension`, each with a NUL-terminated id and a blob.
        unsafe {
            std::slice::from_raw_parts(info.rgExtension, info.cExtension as usize)
                .iter()
                .filter(|e| !e.pszObjId.is_null() && !e.Value.pbData.is_null())
                .map(|e| (String::from_utf8_lossy(e.pszObjId.as_bytes()).into_owned(), std::slice::from_raw_parts(e.Value.pbData, e.Value.cbData as usize).to_vec()))
                .collect()
        }
    }

    fn key(&self) -> Option<Key> {
        // SAFETY: the key info is part of the live CERT_INFO.
        unsafe { import(&self.info().SubjectPublicKeyInfo) }
    }
}

/// The signing certificate, if the pinned intermediate signed it and `time` (the log's) is inside the validity of
/// both. One signature check, not Windows' chain engine: that one may ask the network, wants the root in a store and
/// judges validity by this PC's clock, which is ten minutes of a past day for these certificates.
fn certificate(leaf: &[u8], time: u64) -> Option<Cert> {
    let (leaf, issuer) = (Cert::new(leaf)?, Cert::new(FULCIO)?);
    // SAFETY: two live certificate contexts.
    unsafe {
        CryptVerifyCertificateSignatureEx(
            None,
            X509_ASN_ENCODING,
            CRYPT_VERIFY_CERT_SIGN_SUBJECT_CERT,
            leaf.0.cast(),
            CRYPT_VERIFY_CERT_SIGN_ISSUER_CERT,
            Some(issuer.0.cast()),
            CRYPT_VERIFY_CERT_FLAGS(0),
            None,
        )
    }
    .ok()?;
    // The intermediate's own validity is the only barrier in one case: after it expires (October 2031), against
    // someone who holds its key, while the pinned Rekor key still signs. No genuine material can test that.
    (leaf.valid_at(time) && issuer.valid_at(time)).then_some(leaf)
}

/// DER: a tag, the length, the bytes.
fn der(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    match body.len() {
        n @ 0..=0x7f => out.push(n as u8),
        n @ 0x80..=0xff => out.extend([0x81, n as u8]),
        n => out.extend([0x82, (n >> 8) as u8, n as u8]),
    }
    out.extend_from_slice(body);
    out
}

/// Whether a certificate with these extensions was issued to this repository's release workflow, started by the
/// push of the tag `v<version>` on a GitHub-hosted runner. Each value must be there once and equal, byte for byte,
/// the DER built here: no prefix, no pattern, no other spelling.
fn identity(extensions: &[(String, Vec<u8>)], version: [u32; 3]) -> bool {
    let tag = format!("refs/tags/v{}.{}.{}", version[0], version[1], version[2]);
    let workflow = format!("{REPOSITORY}/{WORKFLOW}@{tag}");
    let utf8 = |n: u8, s: &str| (format!("{FULCIO_OID}{n}"), der(0x0c, s.as_bytes()));
    let want = [
        // Subject alternative name: one URI, the workflow at the tag.
        ("2.5.29.17".to_string(), der(0x30, &der(0x86, workflow.as_bytes()))),
        utf8(8, TOKEN_ISSUER),
        utf8(9, &workflow),
        utf8(11, "github-hosted"),
        utf8(12, REPOSITORY),
        utf8(14, &tag),
        utf8(15, REPOSITORY_ID),
        utf8(17, OWNER_ID),
        utf8(20, "push"),
    ];
    want.iter().all(|(oid, value)| {
        let mut found = extensions.iter().filter(|(o, _)| o == oid);
        found.next().is_some_and(|(_, v)| v == value) && found.next().is_none()
    })
}

/// DSSE's pre-authentication encoding: what the envelope's signature is over.
fn pae(kind: &str, payload: &[u8]) -> Vec<u8> {
    let mut out = format!("DSSEv1 {} {kind} {} ", kind.len(), payload.len()).into_bytes();
    out.extend_from_slice(payload);
    out
}

/// Whether the log entry `body` (already tied to the log by its timestamp) records this statement, this signature
/// and this certificate: without it, a timestamp lifted from any other entry would date this signature.
fn entry_matches(body: &[u8], payload: &[u8], signature: &[u8], leaf: &[u8]) -> bool {
    (|| {
        let b = parse(body)?;
        let spec = object(&b, "spec")?;
        let hash = object(&spec, "payloadHash")?;
        let signed = only(&array(&spec, "signatures")?)?;
        // The verifier is the certificate as PEM, base64 once more.
        let pem = base64(&text(&signed, "verifier")?)?;
        Some(
            text(&b, "kind")? == "dsse"
                && text(&b, "apiVersion")? == "0.0.1"
                && text(&hash, "algorithm")? == "sha256"
                && text(&hash, "value")? == hex(&sha256(payload)?)
                && base64(&text(&signed, "signature")?)? == signature
                && decode(&pem, CRYPT_STRING_BASE64HEADER)? == leaf,
        )
    })()
    .unwrap_or(false)
}

/// Whether the entry is in the log's tree: its hash and the proof's hashes give the root (RFC 9162, 2.1.3.2), and
/// the log's key signed a checkpoint with that size and root.
fn included(b: &Bundle, rekor: &Key) -> bool {
    let node = |tag: u8, left: &[u8], right: &[u8]| sha256(&[&[tag][..], left, right].concat());
    let root = (|| {
        if b.leaf_index >= b.tree_size {
            return None;
        }
        let (mut at, mut last, mut hash) = (b.leaf_index, b.tree_size - 1, node(0, &b.body, &[])?);
        for p in &b.hashes {
            if last == 0 {
                return None;
            }
            if at & 1 == 1 || at == last {
                hash = node(1, p, &hash)?;
                while at & 1 == 0 && at != 0 {
                    at >>= 1;
                    last >>= 1;
                }
            } else {
                hash = node(1, &hash, p)?;
            }
            at >>= 1;
            last >>= 1;
        }
        (last == 0).then_some(hash)
    })();
    root == Some(b.root) && checkpoint(&b.checkpoint, rekor) == Some((b.tree_size, b.root))
}

/// The tree size and root of a checkpoint the pinned log signed: a signed note, `<origin>\n<size>\n<root>\n`, a
/// blank line, then `— <name> <base64 of 4 key id bytes and the signature>` lines.
fn checkpoint(note: &str, rekor: &Key) -> Option<(u64, [u8; 32])> {
    let (body, signatures) = note.split_once("\n\n")?;
    let signed = format!("{body}\n");
    let mut ours = signatures.lines().filter_map(|l| l.strip_prefix("\u{2014} rekor.sigstore.dev ")).filter_map(base64);
    if !ours.any(|s| s.get(..4).is_some_and(|id| hex(id) == LOG_ID[..8]) && ecdsa(rekor, signed.as_bytes(), &s[4..])) {
        return None;
    }
    let mut lines = body.split('\n');
    let tree = lines.next()?.strip_prefix(ORIGIN)?;
    if tree.is_empty() || !tree.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((number(lines.next()?)?, hash32(lines.next()?)?))
}

/// Whether the statement names `name` exactly once, with this SHA-256.
fn names(statement: &[u8], name: &str, sha: &[u8; 32]) -> bool {
    (|| {
        let s = parse(statement)?;
        if text(&s, "_type")? != STATEMENT {
            return None;
        }
        let subjects = array(&s, "subject")?;
        let mut hashes = Vec::new();
        for i in 0..subjects.Size().ok()? {
            let subject = subjects.GetObjectAt(i).ok()?;
            if text(&subject, "name")? == name {
                hashes.push(text(&object(&subject, "digest")?, "sha256")?);
            }
        }
        Some(hashes == [hex(sha)])
    })()
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded from the releases with `gh api repos/CodingDiego/rexplorer/attestations/sha256:<exe> --jq
    /// '.attestations[0].bundle'`; every other bundle in these tests is one of them with something changed.
    const B141: &str = include_str!("attest/rexplorer-1.4.1.sigstore.json");
    const B130: &str = include_str!("attest/rexplorer-1.3.0.sigstore.json");
    /// 1.4.1's statement, signature and certificate with the log's next entry (index 4547326232, logged one second
    /// later, of someone else's statement) in place of its own: `B141` with its `tlogEntries` replaced by what
    /// `https://rekor.sigstore.dev/api/v1/log/entries?logIndex=4547326232` returned on 2026-12-26.
    const NEXT_ENTRY: &str = include_str!("attest/rexplorer-1.4.1-next-entry.sigstore.json");
    /// The x64 exes of the two releases, and 1.4.1's arm64 exe.
    const EXE141: &str = "505b1f2a102b28274227258ddd0236d75ba686d486c2e8fcbbcb4223b97d4aa9";
    const EXE130: &str = "ca17718b08399e1b2870681a49312feeef5402f89b2bbfd8e47f2aebaeccc339";
    const ARM141: &str = "39a1ceab7be13b8ef6fe7cd7d329582737863cc3a86ab30916d6844576006c36";

    fn sha(hex: &str) -> [u8; 32] {
        std::array::from_fn(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
    }

    fn check(bundle: &str) -> Result<(), Reject> {
        verify(bundle.as_bytes(), &sha(EXE141), [1, 4, 1], "x64")
    }

    /// `text` with one character changed, the first letter or digit `skip` or more characters after the `nth`
    /// (from 0) occurrence of `after`: a digit or base64 character becomes another one, so the text still decodes
    /// and only its value differs.
    fn flip(text: &str, after: &str, nth: usize, skip: usize) -> String {
        let mut at = text.match_indices(after).nth(nth).unwrap_or_else(|| panic!("{after} #{nth}")).0 + after.len() + skip;
        while !text.as_bytes()[at].is_ascii_alphanumeric() {
            at += 1;
        }
        let new = match text.as_bytes()[at] {
            old @ b'0'..=b'8' => old + 1,
            b'9' => b'1',
            b'A' => b'B',
            _ => b'A',
        };
        format!("{}{}{}", &text[..at], new as char, &text[at + 1..])
    }

    /// The value of the first `"key":"` in `text`.
    fn value<'a>(text: &'a str, key: &str) -> &'a str {
        let start = text.find(&format!("\"{key}\":\"")).unwrap() + key.len() + 4;
        &text[start..start + text[start..].find('"').unwrap()]
    }

    fn bundle(text: &str) -> Bundle {
        Bundle::read(text.as_bytes()).unwrap()
    }

    #[test]
    fn the_pinned_keys_are_the_ones_sigstore_publishes() {
        assert_eq!(hex(&sha256(FULCIO).unwrap()), "15d795348226b4649f750f5802592c393bee7cc53c3b86982175b7ad087efe47");
        assert_eq!(hex(&sha256(REKOR_KEY).unwrap()), LOG_ID);
        assert!(rekor_key().is_some() && Cert::new(FULCIO).is_some());
    }

    #[test]
    fn the_recorded_releases_verify_for_their_own_version_exe_and_architecture_only() {
        assert_eq!(check(B141), Ok(()));
        assert_eq!(verify(B130.as_bytes(), &sha(EXE130), [1, 3, 0], "x64"), Ok(()));
        assert_eq!(verify(B141.as_bytes(), &sha(ARM141), [1, 4, 1], "arm64"), Ok(()));
        // A valid older release offered as a newer one: its certificate is for another tag.
        assert_eq!(verify(B130.as_bytes(), &sha(EXE130), [1, 4, 1], "x64"), Err(Reject::Identity));
        assert_eq!(verify(B130.as_bytes(), &sha(EXE141), [1, 4, 1], "x64"), Err(Reject::Identity));
        assert_eq!(verify(B141.as_bytes(), &sha(EXE141), [1, 4, 2], "x64"), Err(Reject::Identity));
        assert_eq!(verify(B141.as_bytes(), &sha(EXE141), [1, 4, 10], "x64"), Err(Reject::Identity), "no prefix match");
        assert_eq!(verify(B141.as_bytes(), &sha(EXE141), [11, 4, 1], "x64"), Err(Reject::Identity));
        // Another file of the same release, or other bytes.
        assert_eq!(verify(B141.as_bytes(), &sha(EXE141), [1, 4, 1], "arm64"), Err(Reject::Subject), "the arm64 name with the x64 hash");
        assert_eq!(verify(B141.as_bytes(), &sha(ARM141), [1, 4, 1], "x64"), Err(Reject::Subject));
        let mut other = sha(EXE141);
        other[31] ^= 1;
        assert_eq!(verify(B141.as_bytes(), &other, [1, 4, 1], "x64"), Err(Reject::Subject));
        assert_eq!(verify(B141.as_bytes(), &sha(EXE141), [1, 4, 1], "x64.exe\0"), Err(Reject::Subject));
        assert_eq!(verify(B141.as_bytes(), &sha(EXE141), [1, 4, 1], ""), Err(Reject::Subject));
    }

    #[test]
    fn it_works_on_a_thread_without_com_and_on_one_with_an_apartment() {
        assert_eq!(std::thread::spawn(|| check(B141)).join().unwrap(), Ok(()));
        let sta = std::thread::spawn(|| {
            let _com = crate::com::ComInit::sta();
            check(B141)
        });
        assert_eq!(sta.join().unwrap(), Ok(()));
    }

    #[test]
    fn one_changed_character_anywhere_is_refused_by_the_check_that_guards_it() {
        use Reject::*;
        let cases = [
            ("the statement", flip(B141, "\"payload\":\"", 0, 700), Signature),
            ("its signature", flip(B141, "\"sig\":\"", 0, 40), Signature),
            ("the certificate's body", flip(B141, "\"rawBytes\":\"", 0, 900), Certificate),
            ("the certificate's signature", flip(B141, "\"rawBytes\":\"", 0, 2340), Certificate),
            ("the timestamp's signature", flip(B141, "\"signedEntryTimestamp\":\"", 0, 40), Time),
            ("the logged time", flip(B141, "\"integratedTime\":\"", 0, 9), Time),
            ("the log index", flip(B141, "\"logIndex\":\"", 1, 9), Time),
            ("the logged entry", flip(B141, "\"canonicalizedBody\":\"", 0, 300), Time),
            ("a proof hash", flip(B141, "\"hashes\":[\"", 0, 10), Inclusion),
            ("the entry's place in the tree", flip(B141, "\"logIndex\":\"", 0, 8), Inclusion),
            ("the tree size", flip(B141, "\"treeSize\":\"", 0, 8), Inclusion),
            ("the root", flip(B141, "\"rootHash\":\"", 0, 10), Inclusion),
            ("the checkpoint's root", flip(B141, "\\n200261448\\n", 0, 10), Inclusion),
            ("the checkpoint's size", flip(B141, "\\n20026144", 0, 0), Inclusion),
            ("the checkpoint's signature", flip(B141, " rekor.sigstore.dev wNI9aj", 0, 20), Inclusion),
        ];
        for (what, changed, want) in cases {
            assert_ne!(changed, B141, "{what}");
            assert_eq!(check(&changed), Err(want), "{what}");
        }
    }

    #[test]
    fn only_one_exact_shape_is_read() {
        let entries = &B141[B141.find("\"tlogEntries\":[").unwrap() + 15..B141.rfind("]}}").unwrap()];
        let signature = format!("{{\"sig\":\"{}\"}}", value(B141, "sig"));
        let cases = [
            ("an older bundle format", B141.replace("bundle.v0.3+json", "bundle.v0.2+json")),
            ("a media type that only starts right", B141.replace("bundle.v0.3+json", "bundle.v0.3+json;x")),
            ("no media type", B141.replace("\"mediaType\"", "\"mediatype\"")),
            ("two log entries", B141.replace(entries, &format!("{entries},{entries}"))),
            ("no log entry", B141.replace(entries, "")),
            ("two signatures", B141.replace(&signature, &format!("{signature},{signature}"))),
            ("no signature", B141.replace(&signature, "")),
            ("another payload type", B141.replace("vnd.in-toto+json", "vnd.in-toto+jsonx")),
            ("another kind of entry", B141.replace("\"kind\":\"dsse\"", "\"kind\":\"intoto\"")),
            ("another entry version", B141.replace("\"version\":\"0.0.1\"", "\"version\":\"0.0.2\"")),
            ("another log", flip(B141, "\"keyId\":\"", 0, 5)),
            ("a time with a sign", B141.replace("\"integratedTime\":\"", "\"integratedTime\":\"+")),
            ("a time with a leading zero", B141.replace("\"integratedTime\":\"", "\"integratedTime\":\"0")),
            ("a time as a number", B141.replace("\"integratedTime\":\"1797946414\"", "\"integratedTime\":1797946414")),
            ("white space inside base64", B141.replace("\"sig\":\"MEUC", "\"sig\":\"MEUC\\n\\n\\n\\n")),
            ("base64 without padding", B141.replace("9z8=\"", "9z8\"")),
            ("a root of 31 bytes", B141.replace("\"rootHash\":\"L8zsQD6IDRx9uCqYdjNs7eaIHcAox8Jv+2fDtuMCvTk=\"", "\"rootHash\":\"L8zsQD6IDRx9uCqYdjNs7eaIHcAox8Jv+2fDtuMCvQ==\"")),
            ("no certificate", B141.replace("\"certificate\":{", "\"x509CertificateChain\":{")),
            ("an array", format!("[{B141}]")),
            ("two objects", format!("{B141}{B141}")),
        ];
        for (what, changed) in &cases {
            assert_ne!(changed, B141, "{what}");
            assert_eq!(check(changed), Err(Reject::Shape), "{what}");
        }
        let mut invalid = B141.as_bytes().to_vec();
        invalid[20] = 0xff;
        assert_eq!(verify(&invalid, &sha(EXE141), [1, 4, 1], "x64"), Err(Reject::Shape), "not UTF-8");
    }

    #[test]
    fn empty_cut_short_and_oversized_input_is_refused_whole() {
        assert_eq!(check(""), Err(Reject::Shape));
        assert_eq!(check("{}"), Err(Reject::Shape));
        assert_eq!(check("null"), Err(Reject::Shape));
        for cut in (0..B141.len() - 1).step_by(97) {
            assert_eq!(check(&B141[..cut]), Err(Reject::Shape), "{cut}");
        }
        // White space after the object is still the same JSON: only the cap refuses it.
        let padded = |len: usize| format!("{B141}{}", " ".repeat(len - B141.len()));
        assert_eq!(check(&padded(MAX_BUNDLE)), Ok(()));
        assert_eq!(check(&padded(MAX_BUNDLE + 1)), Err(Reject::Shape));
        assert_eq!(MAX_BUNDLE, 256 << 10);
    }

    #[test]
    fn hostile_json_neither_panics_nor_overflows_the_stack() {
        for open in ["[", "{\"a\":", "{\"dsseEnvelope\":", "[[{\"a\":["] {
            let deep = open.repeat(MAX_BUNDLE / open.len());
            assert_eq!(check(&deep), Err(Reject::Shape), "{open}");
        }
        let long = format!("{{\"mediaType\":\"{}\"}}", "a".repeat(MAX_BUNDLE - 20));
        assert_eq!(check(&long), Err(Reject::Shape));
        // The same key twice: whichever Windows keeps, every check runs on that one reading.
        let twice = B141.replacen("\"mediaType\":", "\"mediaType\":\"x\",\"mediaType\":", 1);
        assert!(matches!(check(&twice), Ok(()) | Err(Reject::Shape)));
        let mut rng = crate::fuzz::Rng::new(7);
        for _ in 0..300 {
            let mut bytes = B141.as_bytes().to_vec();
            for _ in 0..1 + rng.below(3) {
                let at = rng.below(bytes.len());
                bytes[at] = rng.step() as u8;
            }
            fuzz_check(&bytes);
        }
        for _ in 0..300 {
            fuzz_check(rng.text(&["{", "}", "[", "]", "\"", ":", ",", "\\", "mediaType", MEDIA_TYPE, "dsseEnvelope", "tlogEntries", "1", "null", "\u{1F600}", "\0"], 40).as_bytes());
        }
    }

    #[test]
    fn a_der_signature_becomes_r_and_s_of_32_bytes_each() {
        // r = 1, s = 0x0102: short values are padded on the left.
        let short = raw_signature(&[0x30, 0x07, 0x02, 0x01, 0x01, 0x02, 0x02, 0x01, 0x02]).unwrap();
        assert_eq!((short[31], short[62], short[63]), (1, 1, 2));
        assert_eq!(short.iter().filter(|b| **b != 0).count(), 3);
        // The real one: r has its top bit set, so DER spells it with 33 bytes.
        let real = base64(value(B141, "sig")).unwrap();
        assert_eq!((real[3], real[4]), (0x21, 0x00));
        let raw = raw_signature(&real).unwrap();
        assert_eq!(&raw[..32], &real[5..37]);
        assert_eq!(&raw[32..], &real[39..71]);
        // 33 bytes that are a real 33-byte number do not fit.
        let mut big = vec![0x30, 0x26, 0x02, 0x21, 0x01];
        big.extend([0u8; 32]);
        big.extend([0x02, 0x01, 0x01]);
        assert_eq!(raw_signature(&big), None);
        for junk in [&[][..], &[0x30], &[0x02, 0x01, 0x01], b"MEUC"] {
            assert_eq!(raw_signature(junk), None, "{junk:?}");
        }
    }

    #[test]
    fn the_certificate_counts_only_at_the_logged_time() {
        let b = bundle(B141);
        let unix = |t: FILETIME| (((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64) / 10_000_000 - 11_644_473_600;
        let span = |c: &Cert| (unix(c.info().NotBefore), unix(c.info().NotAfter));
        // Issued for ten minutes; the log took the signature inside them.
        let (from, to) = span(&Cert::new(&b.leaf).unwrap());
        assert_eq!(to - from, 600);
        assert!(from <= b.time && b.time <= to);
        assert!(certificate(&b.leaf, b.time).is_some());
        assert!(certificate(&b.leaf, from).is_some() && certificate(&b.leaf, to).is_some(), "both ends count");
        assert!(certificate(&b.leaf, from - 1).is_none(), "a second before it was issued");
        assert!(certificate(&b.leaf, to + 1).is_none(), "a second after it expired");
        assert!(certificate(&b.leaf, 0).is_none() && certificate(&b.leaf, u64::MAX).is_none());
        // The intermediate's own validity, 2022-04-13 to 2031-10-05.
        let issuer = Cert::new(FULCIO).unwrap();
        let (from, to) = span(&issuer);
        assert_eq!((from, to), (1_649_880_375, 1_948_975_018));
        assert!(issuer.valid_at(from) && !issuer.valid_at(from - 1) && issuer.valid_at(to) && !issuer.valid_at(to + 1));
        // A certificate the intermediate did not sign: itself (the root signed it).
        assert!(certificate(FULCIO, b.time).is_none());
        assert!(certificate(b"", b.time).is_none());
    }

    #[test]
    fn every_identity_value_must_be_there_once_and_whole() {
        let ext = Cert::new(&bundle(B141).leaf).unwrap().extensions();
        assert!(identity(&ext, [1, 4, 1]));
        let checked: Vec<String> =
            std::iter::once("2.5.29.17".to_string()).chain([8, 9, 11, 12, 14, 15, 17, 20].map(|n| format!("{FULCIO_OID}{n}"))).collect();
        for oid in &checked {
            let at = ext.iter().position(|(o, _)| o == oid).unwrap_or_else(|| panic!("{oid} is in the certificate"));
            let mut gone = ext.clone();
            gone.remove(at);
            assert!(!identity(&gone, [1, 4, 1]), "{oid} missing");
            let mut twice = ext.clone();
            twice.push(ext[at].clone());
            assert!(!identity(&twice, [1, 4, 1]), "{oid} twice");
            let mut changed = ext.clone();
            *changed[at].1.last_mut().unwrap() ^= 1;
            assert!(!identity(&changed, [1, 4, 1]), "{oid} with another last byte");
            // A value that only starts with the wanted one, its length adjusted to match.
            let mut longer = ext.clone();
            longer[at].1.push(b'x');
            longer[at].1[1] += 1;
            assert!(!identity(&longer, [1, 4, 1]), "{oid} longer");
        }
        // The ids, spelled out: another repository of the same name has other numbers.
        let has = |n: u8, s: &str| ext.contains(&(format!("{FULCIO_OID}{n}"), der(0x0c, s.as_bytes())));
        assert!(has(15, "1412914627") && has(17, "98249751") && has(20, "push") && has(11, "github-hosted"));
        assert!(has(12, "https://github.com/CodingDiego/rexplorer") && has(14, "refs/tags/v1.4.1"));
        assert!(has(8, "https://token.actions.githubusercontent.com"));
        assert!(has(9, "https://github.com/CodingDiego/rexplorer/.github/workflows/release.yml@refs/tags/v1.4.1"));
        // 1.3.0's certificate is for its own tag.
        let old = Cert::new(&bundle(B130).leaf).unwrap().extensions();
        assert!(identity(&old, [1, 3, 0]) && !identity(&old, [1, 4, 1]) && !identity(&ext, [1, 3, 0]));
        assert!(!identity(&[], [1, 4, 1]));
        // DER lengths past one byte.
        assert_eq!(der(0x0c, &[7; 127])[..2], [0x0c, 127]);
        assert_eq!(der(0x0c, &[7; 128])[..3], [0x0c, 0x81, 128]);
        assert_eq!(der(0x0c, &[7; 300])[..4], [0x0c, 0x82, 1, 44]);
    }

    #[test]
    fn the_log_entry_must_be_of_this_statement_signature_and_certificate() {
        let (a, b) = (bundle(B141), bundle(B130));
        assert!(entry_matches(&a.body, &a.payload, &a.signature, &a.leaf));
        assert!(entry_matches(&b.body, &b.payload, &b.signature, &b.leaf));
        // Each of the three taken from the other release, whose own entry is as genuine.
        assert!(!entry_matches(&a.body, &b.payload, &a.signature, &a.leaf), "another statement");
        assert!(!entry_matches(&a.body, &a.payload, &b.signature, &a.leaf), "another signature");
        assert!(!entry_matches(&a.body, &a.payload, &a.signature, &b.leaf), "another certificate");
        assert!(!entry_matches(&b.body, &a.payload, &a.signature, &a.leaf), "another entry");
        let body = String::from_utf8(a.body.clone()).unwrap();
        for (what, changed) in [
            ("another kind", body.replace("\"kind\":\"dsse\"", "\"kind\":\"intoto\"")),
            ("another version", body.replace("\"apiVersion\":\"0.0.1\"", "\"apiVersion\":\"0.0.2\"")),
            ("another hash algorithm", body.replace("\"payloadHash\":{\"algorithm\":\"sha256\"", "\"payloadHash\":{\"algorithm\":\"sha512\"")),
        ] {
            assert_ne!(changed, body, "{what}");
            assert!(!entry_matches(changed.as_bytes(), &a.payload, &a.signature, &a.leaf), "{what}");
        }
        assert!(!entry_matches(b"", &a.payload, &a.signature, &a.leaf));
        assert!(!entry_matches(b"{}", &a.payload, &a.signature, &a.leaf));
    }

    #[test]
    fn a_genuine_log_entry_of_another_signature_dates_nothing() {
        let (own, mixed) = (bundle(B141), bundle(NEXT_ENTRY));
        assert_eq!((&mixed.payload, &mixed.signature, &mixed.leaf), (&own.payload, &own.signature, &own.leaf));
        assert_eq!((mixed.index, mixed.time), (own.index + 1, own.time + 1), "the log's next entry, a second later");
        // Everything else holds: the log signed this entry and its time, the certificate was valid then, the entry is
        // in the tree, and the statement is 1.4.1's own. Only the entry's content says it is of another signature.
        let rekor = rekor_key().unwrap();
        assert!(certificate(&mixed.leaf, mixed.time).is_some() && included(&mixed, &rekor));
        assert!(names(&mixed.payload, "rexplorer-1.4.1-x64.exe", &sha(EXE141)));
        assert!(!entry_matches(&mixed.body, &mixed.payload, &mixed.signature, &mixed.leaf));
        assert_eq!(check(NEXT_ENTRY), Err(Reject::LogEntry));
    }

    #[test]
    fn base64_is_read_strictly() {
        assert_eq!(base64("QUJD"), Some(b"ABC".to_vec()));
        assert_eq!(base64("QQ=="), Some(b"A".to_vec()));
        // Data after the padding is two values in one string: Windows' strict flag refuses what the alphabet allows.
        assert_eq!(base64("QQ==QUJD"), None);
        for bad in ["", "QUJ", "QUJD\n", " QUJD", "QUJ-", "QUJ_", "=QUJ", "Q===", "QUJD\0"] {
            assert_eq!(base64(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_genuine_checkpoint_of_another_tree_state_proves_nothing() {
        // 1.3.0's checkpoint is signed by the log too, but for another size and root.
        let (new, old) = (value(B141, "envelope"), value(B130, "envelope"));
        assert_ne!(new, old);
        assert_eq!(check(&B141.replace(new, old)), Err(Reject::Inclusion));
        let rekor = rekor_key().unwrap();
        let (a, b) = (bundle(B141), bundle(B130));
        assert_eq!(checkpoint(&a.checkpoint, &rekor), Some((a.tree_size, a.root)));
        assert_eq!(checkpoint(&b.checkpoint, &rekor), Some((b.tree_size, b.root)));
        assert_ne!((a.tree_size, a.root), (b.tree_size, b.root));
        for (what, changed) in [
            ("another origin", a.checkpoint.replace("rekor.sigstore.dev - ", "rekor.sigstore.dev.evil - ")),
            ("another signer name", a.checkpoint.replace("\u{2014} rekor.sigstore.dev ", "\u{2014} rekor.sigstore.dev.evil ")),
            // The first base64 character holds only bits of the key id's first byte: the signature after it is intact.
            ("another key id", a.checkpoint.replace("\u{2014} rekor.sigstore.dev wNI9", "\u{2014} rekor.sigstore.dev xNI9")),
            ("no signature", a.checkpoint.split_once("\n\n").unwrap().0.to_string() + "\n\n"),
            ("no blank line", a.checkpoint.replace("\n\n", "\n")),
            ("an extra line", a.checkpoint.replace("\n\n", "\nextra\n\n")),
        ] {
            assert_ne!(changed, a.checkpoint, "{what}");
            assert_eq!(checkpoint(&changed, &rekor), None, "{what}");
        }
        assert_eq!(checkpoint("", &rekor), None);
        // The proof alone, with the entry of another release: the root does not come out.
        let mixed = Bundle { body: b.body.clone(), ..bundle(B141) };
        assert!(included(&a, &rekor) && included(&b, &rekor) && !included(&mixed, &rekor));
        let short = Bundle { hashes: a.hashes[..a.hashes.len() - 1].to_vec(), ..bundle(B141) };
        let long = Bundle { hashes: a.hashes.iter().chain(&a.hashes[..1]).copied().collect(), ..bundle(B141) };
        let outside = Bundle { leaf_index: a.tree_size, ..bundle(B141) };
        assert!(!included(&short, &rekor) && !included(&long, &rekor) && !included(&outside, &rekor));
    }

    #[test]
    fn the_statement_must_name_the_exe_exactly_once() {
        let b = bundle(B141);
        let statement = String::from_utf8(b.payload.clone()).unwrap();
        let (name, hash) = ("rexplorer-1.4.1-x64.exe", sha(EXE141));
        assert!(names(&b.payload, name, &hash));
        assert!(!names(&b.payload, "rexplorer-1.4.1-x64.zip", &hash), "another file's hash");
        assert!(!names(&b.payload, "rexplorer-1.4.1-x64", &hash) && !names(&b.payload, "", &hash));
        // The setup exe has the same bytes under another name: a second entry of this name would be ambiguous.
        let twice = statement.replace("rexplorer-setup-1.4.1-x64.exe", name);
        assert!(!names(twice.as_bytes(), name, &hash), "named twice, even with the same hash");
        let other = statement.replace("https://in-toto.io/Statement/v1", "https://in-toto.io/Statement/v2");
        assert!(!names(other.as_bytes(), name, &hash), "another kind of statement");
        assert!(!names(statement.replace(EXE141, &EXE141.to_uppercase()).as_bytes(), name, &hash), "one spelling of the hash");
        assert!(!names(b"", name, &hash) && !names(b"{}", name, &hash) && !names(b"[]", name, &hash));
    }
}
