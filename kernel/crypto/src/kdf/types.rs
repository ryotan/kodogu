use core::fmt::{Debug, Formatter};
use subtle::ConstantTimeEq;
use suzunari_error::suzunari_error;
use suzunari_error::{ResultExt, ensure};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// Error for [`OutputLength::try_new`]: the length is zero.
#[suzunari_error]
#[suzu(visibility(pub(crate)), display("output length must be greater than 0"))]
pub struct OutputLengthError {}

/// Output key length in bytes. Guaranteed to be > 0.
///
/// Follows the same dual-constructor pattern as other parameter types in this module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputLength(usize);

impl OutputLength {
    /// Creates an output length.
    ///
    /// # Panics
    ///
    /// Panics if `length` is 0.
    pub const fn new(length: usize) -> Self {
        assert!(length > 0, "output length must be greater than 0");
        Self(length)
    }

    /// Creates an output length with validation. For runtime input.
    pub fn try_new(length: usize) -> Result<Self, OutputLengthError> {
        ensure!(length > 0, OutputLengthSnafu);
        Ok(Self(length))
    }

    /// Returns the length in bytes.
    pub const fn get(&self) -> usize {
        self.0
    }
}

/// Derived key material.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct DerivedKey(Vec<u8>);

impl_secret_traits!(DerivedKey);

impl DerivedKey {
    /// Creates key material from a KDF implementation.
    ///
    /// Cannot be constructed from external crates. Only obtained via KDF `derive` methods.
    pub(crate) fn new(bytes: Vec<u8>) -> Self {
        assert!(!bytes.is_empty(), "DerivedKey must not be empty");
        Self(bytes)
    }

    /// Returns as a byte slice.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Returns the length in bytes.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Always returns `false`. Non-empty is guaranteed by construction.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Consumes self and returns the underlying bytes.
    ///
    /// The returned [`Zeroizing`] wrapper ensures the bytes are cleared on drop.
    pub fn into_bytes(mut self) -> Zeroizing<Vec<u8>> {
        // take moves the bytes out, so drop zeroizes an empty Vec
        Zeroizing::new(std::mem::take(&mut self.0))
    }
}

/// HKDF input: IKM (Input Keying Material) and optional salt.
///
/// # Security
///
/// IKM may contain sensitive data (e.g., shared secrets).
/// Automatically zeroized on drop ([`ZeroizeOnDrop`]).
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct HkdfInput {
    /// Input Keying Material. E.g., shared secrets.
    ikm: Vec<u8>,
    /// Salt (optional). When None, HKDF-Extract uses a zero-filled salt of hash length (RFC 5869 §2.2).
    salt: Option<Vec<u8>>,
}

impl Debug for HkdfInput {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("HkdfInput")
            .field("ikm", &"***")
            .field("salt", &self.salt.as_ref().map(|_| "[present]"))
            .finish()
    }
}

impl PartialEq for HkdfInput {
    fn eq(&self, other: &Self) -> bool {
        let ikm_eq: bool = self.ikm.ct_eq(&other.ikm).into();
        let salt_eq: bool = match (&self.salt, &other.salt) {
            (Some(a), Some(b)) => a.ct_eq(b).into(),
            (None, None) => true,
            _ => false,
        };
        // Bitwise AND to avoid short-circuit evaluation (timing attack mitigation)
        ikm_eq & salt_eq
    }
}

impl Eq for HkdfInput {}

impl HkdfInput {
    /// Creates with IKM and salt.
    pub fn new(ikm: Vec<u8>, salt: Option<Vec<u8>>) -> Self {
        Self { ikm, salt }
    }

    /// Creates without salt (RFC 5869 default salt).
    pub fn without_salt(ikm: Vec<u8>) -> Self {
        Self { ikm, salt: None }
    }

    /// Returns the input keying material.
    pub fn ikm(&self) -> &[u8] {
        &self.ikm
    }

    /// Returns the salt.
    pub fn salt(&self) -> Option<&[u8]> {
        self.salt.as_deref()
    }
}

/// Error for [`Pbkdf2Params::try_new`]: `iterations` is zero.
#[suzunari_error]
#[suzu(visibility(pub(crate)), display("iterations must be greater than 0"))]
pub struct Pbkdf2ParamsError {}

/// PBKDF2 parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pbkdf2Params {
    /// Iteration count.
    ///
    /// OWASP 2023 recommendation: minimum 600,000 for PBKDF2-SHA256.
    iterations: u32,
}

impl Pbkdf2Params {
    /// OWASP 2023 recommended value (PBKDF2-SHA256: 600,000 iterations).
    pub const OWASP_RECOMMENDED: Self = Self { iterations: 600_000 };

    /// Creates parameters.
    ///
    /// # Panics
    ///
    /// Panics if `iterations` is 0.
    pub const fn new(iterations: u32) -> Self {
        assert!(iterations > 0, "iterations must be greater than 0");
        Self { iterations }
    }

    /// Creates parameters with validation. For runtime input.
    pub fn try_new(iterations: u32) -> Result<Self, Pbkdf2ParamsError> {
        ensure!(iterations > 0, Pbkdf2ParamsSnafu);
        Ok(Self { iterations })
    }

    /// Returns the iteration count.
    pub const fn iterations(&self) -> u32 {
        self.iterations
    }
}

/// Error for [`Argon2Params::try_new`]: the `argon2` crate rejects the parameters.
#[suzunari_error]
#[suzu(visibility(pub(crate)), display("invalid Argon2 parameters"))]
pub struct Argon2ParamsError {
    source: argon2::Error,
}

/// Argon2id parameters, validated by the `argon2` crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Argon2Params(argon2::Params);

impl Argon2Params {
    /// RFC 9106 §4's FIRST RECOMMENDED option: 2 GiB, t=1, p=4.
    pub const RFC9106_FIRST_RECOMMENDED: Self = Self::new(2_097_152, 1, 4);

    /// RFC 9106 §4's SECOND RECOMMENDED option, for much less memory: 64 MiB, t=3, p=4.
    pub const RFC9106_SECOND_RECOMMENDED: Self = Self::new(65_536, 3, 4);

    /// OWASP Password Storage Cheat Sheet's minimum configuration as of 2026-10: 19 MiB, t=2, p=1.
    pub const OWASP_MINIMUM: Self = Self::new(19_456, 2, 1);

    /// Creates parameters.
    ///
    /// # Panics
    ///
    /// Panics if the `argon2` crate rejects the parameters (see [`Self::try_new`]).
    pub const fn new(memory_kib: u32, time: u32, parallelism: u32) -> Self {
        match argon2::Params::new(memory_kib, time, parallelism, None) {
            Ok(params) => Self(params),
            Err(_) => panic!("invalid Argon2 parameters"),
        }
    }

    /// Creates parameters with validation. For runtime input.
    ///
    /// # Errors
    /// - [`Argon2ParamsError`] if the `argon2` crate rejects the parameters, e.g. `memory_kib` below
    ///   8 × `parallelism` (RFC 9106)
    pub fn try_new(
        memory_kib: u32,
        time: u32,
        parallelism: u32,
    ) -> Result<Self, Argon2ParamsError> {
        argon2::Params::new(memory_kib, time, parallelism, None)
            .map(Self)
            .context(Argon2ParamsSnafu)
    }

    /// Returns the memory cost in KiB.
    pub const fn memory_kib(&self) -> u32 {
        self.0.m_cost()
    }

    /// Returns the time cost (number of passes).
    pub const fn time(&self) -> u32 {
        self.0.t_cost()
    }

    /// Returns the parallelism.
    pub const fn parallelism(&self) -> u32 {
        self.0.p_cost()
    }

    pub(crate) fn inner(&self) -> &argon2::Params {
        &self.0
    }
}

/// Error for [`ScryptParams::try_new`].
#[suzunari_error]
#[suzu(visibility(pub(crate)))]
pub enum ScryptParamsError {
    /// N = 2^log_n is not larger than 1 (RFC 7914).
    #[suzu(display("invalid scrypt parameters: N = 2^{log_n} must be larger than 1"))]
    CostTooSmall { log_n: u8 },

    /// r × p is not below 2^30 (RFC 7914).
    #[suzu(display("invalid scrypt parameters: r × p = {r} × {p} must be below 2^30"))]
    BlockProductTooLarge { r: u32, p: u32 },

    /// The `scrypt` crate rejects the parameters.
    #[suzu(display("the scrypt crate rejects log_n = {log_n}, r = {r}, p = {p}"))]
    Rejected { log_n: u8, r: u32, p: u32, source: scrypt::errors::InvalidParams },

    /// Deriving a key with the parameters needs more memory than the limit.
    #[suzu(display(
        "scrypt with log_n = {log_n}, r = {r}, p = {p} needs {required} bytes of memory, more than the limit of {limit}"
    ))]
    MemoryLimitExceeded { log_n: u8, r: u32, p: u32, required: u128, limit: u64 },
}

/// Scrypt parameters with N larger than 1 and r × p below 2^30 (RFC 7914), otherwise validated by the `scrypt` crate.
///
/// N is not required to be below 2^(128 × `r` / 8). RFC 7914 states this limit, but its erratum 5971 (status Reported)
/// proposes to remove it, and scrypt 0.12 does not check it.
///
/// The memory that deriving a key needs is limited, because the `scrypt` crate panics or aborts the process instead of
/// reporting an error when it cannot allocate it.
#[derive(Debug, Clone)]
pub struct ScryptParams(scrypt::Params);

impl ScryptParams {
    /// The memory limit in bytes that [`Self::new`] and [`Self::try_new`] apply: 129 MiB.
    ///
    /// The `scrypt` crate's recommended parameters need 128 MiB for N, and slightly more for r and p. The remaining
    /// 1 MiB leaves room for a larger p with the same N and r.
    pub const DEFAULT_MEMORY_LIMIT: u64 = 129 * 1024 * 1024;

    /// The `scrypt` crate's recommended parameters ([`scrypt::Params::RECOMMENDED`]).
    pub fn recommended() -> Self {
        Self(scrypt::Params::RECOMMENDED)
    }

    /// Creates parameters that need at most [`Self::DEFAULT_MEMORY_LIMIT`] bytes of memory.
    ///
    /// # Panics
    ///
    /// Panics if the parameters are invalid or need more memory (see [`Self::try_new`]).
    pub fn new(log_n: u8, r: u32, p: u32) -> Self {
        match Self::try_new(log_n, r, p) {
            Ok(params) => params,
            Err(error) => panic!("{error}"),
        }
    }

    /// Creates parameters that need at most [`Self::DEFAULT_MEMORY_LIMIT`] bytes of memory, with validation. For
    /// runtime input.
    ///
    /// # Errors
    /// See [`Self::try_new_with_memory_limit`].
    pub fn try_new(log_n: u8, r: u32, p: u32) -> Result<Self, ScryptParamsError> {
        Self::try_new_with_memory_limit(log_n, r, p, Self::DEFAULT_MEMORY_LIMIT)
    }

    /// Creates parameters that need at most `memory_limit` bytes of memory, with validation. For runtime input.
    ///
    /// Deriving a key needs 128 × `r` × (2^`log_n` + `p` + 1) bytes. It still panics or aborts the process when less
    /// memory than that is available, even within the limit. The limit does not bound the computation time, which also
    /// grows with `p`.
    ///
    /// # Errors
    /// - [`ScryptParamsError::CostTooSmall`] if N = 2^`log_n` is not larger than 1 (RFC 7914)
    /// - [`ScryptParamsError::BlockProductTooLarge`] if `r` × `p` is not below 2^30 (RFC 7914)
    /// - [`ScryptParamsError::Rejected`] if the `scrypt` crate rejects the parameters, e.g. zero `r` or `p`, or
    ///   memory for N = 2^`log_n` not fitting in `usize`
    /// - [`ScryptParamsError::MemoryLimitExceeded`] if the parameters need more than `memory_limit` bytes
    pub fn try_new_with_memory_limit(
        log_n: u8,
        r: u32,
        p: u32,
        memory_limit: u64,
    ) -> Result<Self, ScryptParamsError> {
        // The `scrypt` crate accepts log_n = 0, an N of 1 that RFC 7914 does not allow.
        ensure!(log_n > 0, CostTooSmallSnafu { log_n });
        // scrypt 0.12 checks r × p < 2^30 with a u32 multiplication, which panics in debug builds when the product is
        // 2^32 or more, and in release builds can wrap around below 2^30 and pass.
        ensure!(u64::from(r) * u64::from(p) < 1 << 30, BlockProductTooLargeSnafu { r, p });
        let params = scrypt::Params::new(log_n, r, p).context(RejectedSnafu { log_n, r, p })?;

        // The sizes of the buffers scrypt 0.12 allocates: 128 × r × N for V, 128 × r × p for B and 128 × r for T
        let required = 128 * u128::from(r) * ((1u128 << log_n) + u128::from(p) + 1);
        ensure!(
            required <= u128::from(memory_limit),
            MemoryLimitExceededSnafu { log_n, r, p, required, limit: memory_limit }
        );
        Ok(Self(params))
    }

    /// Returns log_n, the base-2 logarithm of the CPU/memory cost N.
    pub fn log_n(&self) -> u8 {
        self.0.log_n()
    }

    /// Returns the block size r.
    pub fn r(&self) -> u32 {
        self.0.r()
    }

    /// Returns the parallelization p.
    pub fn p(&self) -> u32 {
        self.0.p()
    }

    pub(crate) fn inner(&self) -> &scrypt::Params {
        &self.0
    }
}

impl PartialEq for ScryptParams {
    fn eq(&self, other: &Self) -> bool {
        (self.log_n(), self.r(), self.p()) == (other.log_n(), other.r(), other.p())
    }
}

impl Eq for ScryptParams {}

/// Error for [`BcryptPbkdfParams::try_new`]: `rounds` is zero.
#[suzunari_error]
#[suzu(visibility(pub(crate)), display("rounds must be greater than 0"))]
pub struct BcryptPbkdfParamsError {}

/// bcrypt-pbkdf parameters.
///
/// Used for OpenSSH key file encryption.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BcryptPbkdfParams {
    /// Round count (minimum 1).
    ///
    /// OpenSSH default: 16. For higher security: 64+.
    rounds: u32,
}

impl BcryptPbkdfParams {
    /// OpenSSH default value (16 rounds).
    pub const OPENSSH_DEFAULT: Self = Self { rounds: 16 };

    /// Creates parameters.
    ///
    /// # Panics
    ///
    /// Panics if `rounds` is 0.
    pub const fn new(rounds: u32) -> Self {
        assert!(rounds > 0, "rounds must be greater than 0");
        Self { rounds }
    }

    /// Creates parameters with validation. For runtime input.
    pub fn try_new(rounds: u32) -> Result<Self, BcryptPbkdfParamsError> {
        ensure!(rounds > 0, BcryptPbkdfParamsSnafu);
        Ok(Self { rounds })
    }

    /// Returns the round count.
    pub const fn rounds(&self) -> u32 {
        self.rounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ========================================
    // OutputLength tests
    // ========================================

    #[test]
    fn test_output_length_new() {
        let ol = OutputLength::new(32);
        assert_eq!(ol.get(), 32);
    }

    #[test]
    fn test_output_length_try_new_ok() {
        let ol = OutputLength::try_new(32).unwrap();
        assert_eq!(ol.get(), 32);
    }

    #[test]
    fn test_output_length_try_new_zero() {
        assert!(OutputLength::try_new(0).is_err());
    }

    #[test]
    #[should_panic(expected = "output length must be greater than 0")]
    fn test_output_length_new_zero_panics() {
        OutputLength::new(0);
    }

    #[test]
    fn test_output_length_error_display() {
        assert_eq!(
            OutputLength::try_new(0).unwrap_err().to_string(),
            "output length must be greater than 0"
        );
    }

    #[test]
    fn test_derived_key_new() {
        let data = vec![1, 2, 3, 4];
        let key = DerivedKey::new(data.clone());
        assert_eq!(key.as_bytes(), &data);
        assert_eq!(key.len(), 4);
        assert!(!key.is_empty());
    }

    #[test]
    fn test_derived_key_into_bytes() {
        let data = vec![1, 2, 3, 4];
        let key = DerivedKey::new(data.clone());
        assert_eq!(*key.into_bytes(), data);
    }

    #[test]
    fn test_derived_key_debug_hides_key_material() {
        let key = DerivedKey::new(vec![0xDE, 0xAD, 0xBE, 0xEF]);
        let debug = format!("{:?}", key);
        assert!(debug.contains("***"), "Debug output must hide key material");
        assert!(!debug.contains("dead"), "Debug output must not contain key material");
        assert!(!debug.contains("DEAD"), "Debug output must not contain key material");
    }

    #[test]
    fn test_hkdf_input_without_salt() {
        let input = HkdfInput::without_salt(b"ikm".to_vec());
        assert_eq!(input.ikm(), b"ikm");
        assert!(input.salt().is_none());
    }

    #[test]
    fn test_hkdf_input_with_salt() {
        let input = HkdfInput::new(b"ikm".to_vec(), Some(b"salt".to_vec()));
        assert_eq!(input.ikm(), b"ikm");
        assert_eq!(input.salt(), Some(b"salt".as_slice()));
    }

    #[test]
    fn test_hkdf_input_debug_hides_ikm() {
        let input = HkdfInput::new(b"secret-ikm".to_vec(), Some(b"salt".to_vec()));
        let debug = format!("{:?}", input);
        assert!(debug.contains("***"), "Debug output must hide IKM");
        assert!(!debug.contains("secret-ikm"), "Debug output must not contain IKM");
    }

    #[test]
    fn test_pbkdf2_params_owasp_recommended() {
        assert_eq!(Pbkdf2Params::OWASP_RECOMMENDED.iterations(), 600_000);
    }

    #[test]
    fn test_argon2_params_presets() {
        let presets = [
            (Argon2Params::RFC9106_FIRST_RECOMMENDED, (2_097_152, 1, 4)),
            (Argon2Params::RFC9106_SECOND_RECOMMENDED, (65_536, 3, 4)),
            (Argon2Params::OWASP_MINIMUM, (19_456, 2, 1)),
        ];
        for (params, expected) in presets {
            assert_eq!((params.memory_kib(), params.time(), params.parallelism()), expected);
        }
    }

    #[test]
    fn test_derived_key_constant_time_eq() {
        let key1 = DerivedKey::new(vec![1, 2, 3]);
        let key2 = DerivedKey::new(vec![1, 2, 3]);
        let key3 = DerivedKey::new(vec![4, 5, 6]);
        let key4 = DerivedKey::new(vec![1, 2, 3, 4]);
        assert_eq!(key1, key2);
        assert_ne!(key1, key3);
        assert_ne!(key1, key4, "different lengths must not be equal");
    }

    #[test]
    fn test_hkdf_input_constant_time_eq() {
        let input1 = HkdfInput::new(b"ikm".to_vec(), Some(b"salt".to_vec()));
        let input2 = HkdfInput::new(b"ikm".to_vec(), Some(b"salt".to_vec()));
        let input3 = HkdfInput::new(b"other".to_vec(), Some(b"salt".to_vec()));
        let input4 = HkdfInput::new(b"ikm".to_vec(), Some(b"other".to_vec()));
        let input5 = HkdfInput::new(b"ikm".to_vec(), None);
        let input6 = HkdfInput::without_salt(b"ikm".to_vec());
        assert_eq!(input1, input2);
        assert_ne!(input1, input3);
        assert_ne!(input1, input4);
        assert_ne!(input1, input5);
        assert_eq!(input5, input6);
    }

    #[test]
    fn test_scrypt_params_recommended() {
        let p = ScryptParams::recommended();
        assert_eq!(p.log_n(), scrypt::Params::RECOMMENDED_LOG_N);
        assert_eq!(p.r(), scrypt::Params::RECOMMENDED_R);
        assert_eq!(p.p(), scrypt::Params::RECOMMENDED_P);
    }

    // ========================================
    // try_new tests
    // ========================================

    #[test]
    fn test_pbkdf2_params_try_new_ok() {
        let p = Pbkdf2Params::try_new(1000).unwrap();
        assert_eq!(p.iterations(), 1000);
    }

    #[test]
    fn test_pbkdf2_params_try_new_zero() {
        assert!(Pbkdf2Params::try_new(0).is_err());
    }

    #[test]
    fn test_argon2_params_try_new_ok() {
        let p = Argon2Params::try_new(8, 1, 1).unwrap();
        assert_eq!(p.memory_kib(), 8);
        assert_eq!(p.time(), 1);
        assert_eq!(p.parallelism(), 1);
    }

    #[test]
    fn test_argon2_params_try_new_rejects() {
        // Zero memory, time, and parallelism; memory below 8 × parallelism
        for (memory_kib, time, parallelism) in [(0, 1, 1), (8, 0, 1), (8, 1, 0), (8, 1, 4)] {
            assert!(
                Argon2Params::try_new(memory_kib, time, parallelism).is_err(),
                "{memory_kib}, {time}, {parallelism}"
            );
        }
    }

    // The cases are generated from scrypt_params.pict and scrypt_params.seed beside this file. Their expected outcomes
    // follow RFC 7914, except for its limit on N that `ScryptParams` does not apply, and the conditions documented by
    // `scrypt::Params::new`, in the order `try_new` checks them. The cases limited to 64-bit targets need more memory
    // than a 32-bit usize can express. `scrypt_memory_limit_cases!` covers the memory limit.
    macro_rules! scrypt_params_cases {
        ($($(#[$meta:meta])* $name:ident: ($log_n:expr, $r:expr, $p:expr, $error:expr $(,)?)),+ $(,)?) => {
            $($(#[$meta])*
            #[test]
            fn $name() {
                let expected: Option<&str> = $error;
                let actual = ScryptParams::try_new_with_memory_limit($log_n, $r, $p, u64::MAX);
                assert_eq!(
                    actual.as_ref().map(|params| (params.log_n(), params.r(), params.p())).map_err(ToString::to_string),
                    expected.map_or(Ok(($log_n, $r, $p)), |message| Err(message.to_owned())),
                );
            })+
        };
    }

    scrypt_params_cases! {
        test_scrypt_params_log_n_1_r_1_p_1: (
            1, 1, 1, None,
        ),
        test_scrypt_params_log_n_16_r_1_p_1: (
            16, 1, 1, None,
        ),
        #[cfg(target_pointer_width = "64")]
        test_scrypt_params_log_n_56_r_1_p_1: (
            56, 1, 1, None,
        ),
        test_scrypt_params_log_n_57_r_1_p_1: (
            57, 1, 1, Some("the scrypt crate rejects log_n = 57, r = 1, p = 1"),
        ),
        test_scrypt_params_log_n_64_r_1_p_1: (
            64, 1, 1, Some("the scrypt crate rejects log_n = 64, r = 1, p = 1"),
        ),
        test_scrypt_params_log_n_1_r_0_p_1: (
            1, 0, 1, Some("the scrypt crate rejects log_n = 1, r = 0, p = 1"),
        ),
        test_scrypt_params_log_n_1_r_1_p_0: (
            1, 1, 0, Some("the scrypt crate rejects log_n = 1, r = 1, p = 0"),
        ),
        #[cfg(target_pointer_width = "64")]
        test_scrypt_params_log_n_1_r_1_p_1073741823: (
            1, 1, 1073741823, None,
        ),
        test_scrypt_params_log_n_1_r_32768_p_32768: (
            1, 32768, 32768, Some("invalid scrypt parameters: r × p = 32768 × 32768 must be below 2^30"),
        ),
        test_scrypt_params_log_n_1_r_65536_p_65536: (
            1, 65536, 65536, Some("invalid scrypt parameters: r × p = 65536 × 65536 must be below 2^30"),
        ),
        test_scrypt_params_log_n_1_r_65536_p_65537: (
            1, 65536, 65537, Some("invalid scrypt parameters: r × p = 65536 × 65537 must be below 2^30"),
        ),
        test_scrypt_params_log_n_1_r_65536_p_81920: (
            1, 65536, 81920, Some("invalid scrypt parameters: r × p = 65536 × 81920 must be below 2^30"),
        ),
        test_scrypt_params_log_n_1_r_0_p_4294967295: (
            1, 0, 4294967295, Some("the scrypt crate rejects log_n = 1, r = 0, p = 4294967295"),
        ),
        test_scrypt_params_log_n_0_r_1_p_1: (
            0, 1, 1, Some("invalid scrypt parameters: N = 2^0 must be larger than 1"),
        ),
        test_scrypt_params_log_n_0_r_0_p_1: (
            0, 0, 1, Some("invalid scrypt parameters: N = 2^0 must be larger than 1"),
        ),
        test_scrypt_params_log_n_0_r_32768_p_32768: (
            0, 32768, 32768, Some("invalid scrypt parameters: N = 2^0 must be larger than 1"),
        ),
        test_scrypt_params_log_n_64_r_32768_p_32768: (
            64, 32768, 32768, Some("invalid scrypt parameters: r × p = 32768 × 32768 must be below 2^30"),
        ),
        test_scrypt_params_log_n_64_r_0_p_1: (
            64, 0, 1, Some("the scrypt crate rejects log_n = 64, r = 0, p = 1"),
        ),
        test_scrypt_params_log_n_64_r_65536_p_65536: (
            64, 65536, 65536, Some("invalid scrypt parameters: r × p = 65536 × 65536 must be below 2^30"),
        ),
        test_scrypt_params_log_n_57_r_0_p_1073741823: (
            57, 0, 1073741823, Some("the scrypt crate rejects log_n = 57, r = 0, p = 1073741823"),
        ),
        test_scrypt_params_log_n_64_r_65536_p_1073741823: (
            64, 65536, 1073741823, Some("invalid scrypt parameters: r × p = 65536 × 1073741823 must be below 2^30"),
        ),
        test_scrypt_params_log_n_57_r_32768_p_81920: (
            57, 32768, 81920, Some("invalid scrypt parameters: r × p = 32768 × 81920 must be below 2^30"),
        ),
        test_scrypt_params_log_n_57_r_65536_p_0: (
            57, 65536, 0, Some("the scrypt crate rejects log_n = 57, r = 65536, p = 0"),
        ),
        test_scrypt_params_log_n_16_r_0_p_65536: (
            16, 0, 65536, Some("the scrypt crate rejects log_n = 16, r = 0, p = 65536"),
        ),
        test_scrypt_params_log_n_0_r_65536_p_1073741823: (
            0, 65536, 1073741823, Some("invalid scrypt parameters: N = 2^0 must be larger than 1"),
        ),
        test_scrypt_params_log_n_0_r_0_p_81920: (
            0, 0, 81920, Some("invalid scrypt parameters: N = 2^0 must be larger than 1"),
        ),
        test_scrypt_params_log_n_16_r_65536_p_32768: (
            16, 65536, 32768, Some("invalid scrypt parameters: r × p = 65536 × 32768 must be below 2^30"),
        ),
        test_scrypt_params_log_n_56_r_32768_p_1073741823: (
            56, 32768, 1073741823, Some("invalid scrypt parameters: r × p = 32768 × 1073741823 must be below 2^30"),
        ),
        test_scrypt_params_log_n_64_r_1_p_81920: (
            64, 1, 81920, Some("the scrypt crate rejects log_n = 64, r = 1, p = 81920"),
        ),
        test_scrypt_params_log_n_56_r_65536_p_4294967295: (
            56, 65536, 4294967295, Some("invalid scrypt parameters: r × p = 65536 × 4294967295 must be below 2^30"),
        ),
        test_scrypt_params_log_n_57_r_32768_p_4294967295: (
            57, 32768, 4294967295, Some("invalid scrypt parameters: r × p = 32768 × 4294967295 must be below 2^30"),
        ),
        test_scrypt_params_log_n_16_r_32768_p_1073741823: (
            16, 32768, 1073741823, Some("invalid scrypt parameters: r × p = 32768 × 1073741823 must be below 2^30"),
        ),
        test_scrypt_params_log_n_16_r_1_p_4294967295: (
            16, 1, 4294967295, Some("invalid scrypt parameters: r × p = 1 × 4294967295 must be below 2^30"),
        ),
        test_scrypt_params_log_n_57_r_1_p_65536: (
            57, 1, 65536, Some("the scrypt crate rejects log_n = 57, r = 1, p = 65536"),
        ),
        test_scrypt_params_log_n_64_r_65536_p_4294967295: (
            64, 65536, 4294967295, Some("invalid scrypt parameters: r × p = 65536 × 4294967295 must be below 2^30"),
        ),
        test_scrypt_params_log_n_56_r_0_p_65537: (
            56, 0, 65537, Some("the scrypt crate rejects log_n = 56, r = 0, p = 65537"),
        ),
        test_scrypt_params_log_n_0_r_32768_p_65536: (
            0, 32768, 65536, Some("invalid scrypt parameters: N = 2^0 must be larger than 1"),
        ),
        #[cfg(target_pointer_width = "64")]
        test_scrypt_params_log_n_56_r_1_p_32768: (
            56, 1, 32768, None,
        ),
        test_scrypt_params_log_n_64_r_1_p_65537: (
            64, 1, 65537, Some("the scrypt crate rejects log_n = 64, r = 1, p = 65537"),
        ),
        test_scrypt_params_log_n_16_r_1_p_81920: (
            16, 1, 81920, None,
        ),
        test_scrypt_params_log_n_16_r_0_p_0: (
            16, 0, 0, Some("the scrypt crate rejects log_n = 16, r = 0, p = 0"),
        ),
        test_scrypt_params_log_n_64_r_32768_p_0: (
            64, 32768, 0, Some("the scrypt crate rejects log_n = 64, r = 32768, p = 0"),
        ),
        test_scrypt_params_log_n_57_r_32768_p_65537: (
            57, 32768, 65537, Some("invalid scrypt parameters: r × p = 32768 × 65537 must be below 2^30"),
        ),
        test_scrypt_params_log_n_56_r_32768_p_65536: (
            56, 32768, 65536, Some("invalid scrypt parameters: r × p = 32768 × 65536 must be below 2^30"),
        ),
        test_scrypt_params_log_n_56_r_1_p_0: (
            56, 1, 0, Some("the scrypt crate rejects log_n = 56, r = 1, p = 0"),
        ),
        test_scrypt_params_log_n_16_r_32768_p_65537: (
            16, 32768, 65537, Some("invalid scrypt parameters: r × p = 32768 × 65537 must be below 2^30"),
        ),
        test_scrypt_params_log_n_57_r_0_p_32768: (
            57, 0, 32768, Some("the scrypt crate rejects log_n = 57, r = 0, p = 32768"),
        ),
        test_scrypt_params_log_n_0_r_0_p_4294967295: (
            0, 0, 4294967295, Some("invalid scrypt parameters: N = 2^0 must be larger than 1"),
        ),
        test_scrypt_params_log_n_0_r_0_p_65537: (
            0, 0, 65537, Some("invalid scrypt parameters: N = 2^0 must be larger than 1"),
        ),
        test_scrypt_params_log_n_56_r_65536_p_81920: (
            56, 65536, 81920, Some("invalid scrypt parameters: r × p = 65536 × 81920 must be below 2^30"),
        ),
        test_scrypt_params_log_n_0_r_65536_p_1: (
            0, 65536, 1, Some("invalid scrypt parameters: N = 2^0 must be larger than 1"),
        ),
        test_scrypt_params_log_n_56_r_32768_p_1: (
            56, 32768, 1, Some("the scrypt crate rejects log_n = 56, r = 32768, p = 1"),
        ),
        test_scrypt_params_log_n_0_r_0_p_0: (
            0, 0, 0, Some("invalid scrypt parameters: N = 2^0 must be larger than 1"),
        ),
    }

    macro_rules! scrypt_memory_limit_cases {
        ($($name:ident: ($params:expr, $error:expr $(,)?)),+ $(,)?) => {
            $(#[test]
            fn $name() {
                let expected: Result<(), &str> = $error;
                let actual: Result<ScryptParams, ScryptParamsError> = $params;
                assert_eq!(actual.map(|_| ()).map_err(|error| error.to_string()), expected.map_err(str::to_owned));
            })+
        };
    }

    scrypt_memory_limit_cases! {
        // 128 × 8 × (2^4 + 2 + 1) = 19456 bytes
        test_scrypt_params_needing_exactly_the_memory_limit_are_accepted: (
            ScryptParams::try_new_with_memory_limit(4, 8, 2, 19_456), Ok(()),
        ),
        test_scrypt_params_needing_one_byte_more_than_the_memory_limit_are_rejected: (
            ScryptParams::try_new_with_memory_limit(4, 8, 2, 19_455),
            Err("scrypt with log_n = 4, r = 8, p = 2 needs 19456 bytes of memory, more than the limit of 19455"),
        ),
        // 128 × 1 × (2^1 + p + 1) bytes, with the default limit of 135266304 bytes
        test_scrypt_params_needing_exactly_the_default_memory_limit_are_accepted: (
            ScryptParams::try_new(1, 1, 1_056_765), Ok(()),
        ),
        test_scrypt_params_needing_more_than_the_default_memory_limit_because_of_p_are_rejected: (
            ScryptParams::try_new(1, 1, 1_056_766),
            Err("scrypt with log_n = 1, r = 1, p = 1056766 needs 135266432 bytes of memory, \
                 more than the limit of 135266304"),
        ),
        test_scrypt_params_needing_more_than_the_default_memory_limit_because_of_n_are_rejected: (
            ScryptParams::try_new(18, 8, 1),
            Err("scrypt with log_n = 18, r = 8, p = 1 needs 268437504 bytes of memory, \
                 more than the limit of 135266304"),
        ),
        test_scrypt_params_over_the_default_memory_limit_are_accepted_with_a_higher_limit: (
            ScryptParams::try_new_with_memory_limit(18, 8, 1, 268_437_504), Ok(()),
        ),
        test_scrypt_params_recommended_with_a_larger_p_are_accepted_by_default: (
            ScryptParams::try_new(17, 8, 2), Ok(()),
        ),
        test_scrypt_params_invalid_and_over_the_memory_limit_are_reported_as_invalid: (
            ScryptParams::try_new_with_memory_limit(18, 8, 0, 0),
            Err("the scrypt crate rejects log_n = 18, r = 8, p = 0"),
        ),
    }

    #[test]
    fn test_scrypt_params_recommended_are_within_the_default_memory_limit() {
        let recommended = ScryptParams::recommended();
        let params = ScryptParams::try_new(recommended.log_n(), recommended.r(), recommended.p());
        assert_eq!(params.unwrap(), recommended);
    }

    #[test]
    #[should_panic(expected = "needs 268437504 bytes of memory, more than the limit of 135266304")]
    fn test_scrypt_params_new_panics_over_the_default_memory_limit() {
        ScryptParams::new(18, 8, 1);
    }

    #[test]
    fn test_scrypt_params_rejected_by_scrypt_keep_its_error_as_source() {
        let error = ScryptParams::try_new(4, 0, 1).unwrap_err();
        let source = std::error::Error::source(&error)
            .and_then(|source| source.downcast_ref::<scrypt::errors::InvalidParams>());
        assert_eq!(source, Some(&scrypt::errors::InvalidParams));
    }

    #[test]
    fn test_scrypt_params_rejected_block_product_has_no_source() {
        let error = ScryptParams::try_new(4, 1 << 16, 1 << 16).unwrap_err();
        assert!(std::error::Error::source(&error).is_none());
    }

    // The memory checks of the `scrypt` crate depend on the width of usize; with log_n = 4 they reject none of these
    // parameters on 64-bit targets.
    #[cfg(target_pointer_width = "64")]
    proptest::proptest! {
        #[test]
        fn test_scrypt_params_accept_exactly_nonzero_r_and_p_with_block_product_below_2_30(
            r in proptest::prop_oneof![proptest::prelude::Just(0u32), 1u32..=1 << 17, proptest::prelude::any::<u32>()],
            p in proptest::prop_oneof![proptest::prelude::Just(0u32), 1u32..=1 << 17, proptest::prelude::any::<u32>()],
        ) {
            proptest::prop_assert_eq!(
                ScryptParams::try_new_with_memory_limit(4, r, p, u64::MAX).is_ok(),
                r > 0 && p > 0 && u64::from(r) * u64::from(p) < 1 << 30,
            );
        }
    }

    #[test]
    fn test_bcrypt_pbkdf_params_try_new_ok() {
        let p = BcryptPbkdfParams::try_new(16).unwrap();
        assert_eq!(p.rounds(), 16);
    }

    #[test]
    fn test_bcrypt_pbkdf_params_try_new_zero() {
        assert!(BcryptPbkdfParams::try_new(0).is_err());
    }

    #[test]
    fn test_bcrypt_pbkdf_params_openssh_default() {
        assert_eq!(BcryptPbkdfParams::OPENSSH_DEFAULT.rounds(), 16);
    }

    // ========================================
    // Display tests
    // ========================================

    #[test]
    fn test_pbkdf2_params_error_display() {
        assert_eq!(
            Pbkdf2Params::try_new(0).unwrap_err().to_string(),
            "iterations must be greater than 0"
        );
    }

    #[test]
    fn test_argon2_params_error_display() {
        assert_eq!(
            Argon2Params::try_new(8, 1, 4).unwrap_err().to_string(),
            "invalid Argon2 parameters"
        );
    }

    #[test]
    fn test_bcrypt_pbkdf_params_error_display() {
        assert_eq!(
            BcryptPbkdfParams::try_new(0).unwrap_err().to_string(),
            "rounds must be greater than 0"
        );
    }

    // ========================================
    // Panic guard tests
    // ========================================

    #[test]
    #[should_panic(expected = "DerivedKey must not be empty")]
    fn test_derived_key_new_empty_panics() {
        DerivedKey::new(vec![]);
    }

    #[test]
    #[should_panic(expected = "iterations must be greater than 0")]
    fn test_pbkdf2_params_new_zero_panics() {
        Pbkdf2Params::new(0);
    }

    #[test]
    #[should_panic(expected = "invalid Argon2 parameters")]
    fn test_argon2_params_new_invalid_panics() {
        Argon2Params::new(8, 1, 4);
    }

    #[test]
    #[should_panic(expected = "the scrypt crate rejects log_n = 4, r = 0, p = 1")]
    fn test_scrypt_params_new_invalid_panics() {
        ScryptParams::new(4, 0, 1);
    }

    #[test]
    #[should_panic(expected = "rounds must be greater than 0")]
    fn test_bcrypt_pbkdf_params_new_zero_panics() {
        BcryptPbkdfParams::new(0);
    }
}
