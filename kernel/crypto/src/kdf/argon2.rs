use super::errors::{Argon2InvalidParamsError, Argon2OutOfMemoryError, KdfError};
use super::traits::PasswordDeriver;
use super::types::{Argon2Params, DerivedKey, OutputLength};
use argon2::{Algorithm, Argon2 as Argon2Impl, Version};
use suzunari_error::ResultExt;
use zeroize::Zeroizing;

/// Argon2id key derivation function (RFC 9106).
///
/// Recommended Argon2 variant combining side-channel resistance and time-memory trade-off resistance.
/// Zero-sized type (ZST) with no runtime overhead.
///
/// # Example
///
/// ```
/// use crypto::{Argon2id, PasswordDeriver, Argon2Params, OutputLength};
///
/// let deriver = Argon2id;
/// // Low-cost parameters for testing (use a preset such as `Argon2Params::RFC9106_SECOND_RECOMMENDED` in production)
/// let params = Argon2Params::new(8, 1, 1);
/// let key = deriver.derive(b"password", b"saltsaltsaltsalt", &params, OutputLength::new(32)).unwrap();
/// assert_eq!(key.len(), 32);
/// ```
#[derive(Default, Copy, Debug, Clone, Eq, PartialEq)]
pub struct Argon2id;

impl PasswordDeriver for Argon2id {
    type Params = Argon2Params;
    type Error = KdfError;

    fn derive(
        &self,
        password: &[u8],
        salt: &[u8],
        params: &Self::Params,
        length: OutputLength,
    ) -> Result<DerivedKey, Self::Error> {
        let argon2 = Argon2Impl::new(Algorithm::Argon2id, Version::V0x13, params.inner().clone());
        let mut output = Zeroizing::new(vec![0u8; length.get()]);
        classify(argon2.hash_password_into(password, salt, &mut output), params)?;

        Ok(DerivedKey::new(std::mem::take(&mut output)))
    }
}

/// Separates the failure to allocate the working memory, which depends on the machine, from the rejected inputs.
///
/// Lists every variant so that a variant added by a new `argon2` release fails to compile until it is classified by
/// its meaning.
fn classify(result: argon2::Result<()>, params: &Argon2Params) -> Result<(), KdfError> {
    use argon2::Error;
    match result {
        Ok(()) => Ok(()),
        Err(Error::OutOfMemory) => {
            result.context(Argon2OutOfMemoryError { memory_kib: params.memory_kib() })
        }
        Err(
            Error::AdTooLong
            | Error::AlgorithmInvalid
            | Error::B64Encoding(_)
            | Error::KeyIdTooLong
            | Error::MemoryTooLittle
            | Error::MemoryTooMuch
            | Error::OutputTooShort
            | Error::OutputTooLong
            | Error::PwdTooLong
            | Error::SaltTooShort
            | Error::SaltTooLong
            | Error::SecretTooLong
            | Error::ThreadsTooFew
            | Error::ThreadsTooMany
            | Error::TimeTooSmall
            | Error::VersionInvalid,
        ) => result.context(Argon2InvalidParamsError),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kdf::helpers::test_helpers::*;

    const LEN32: OutputLength = OutputLength::new(32);

    // Low-cost parameters for fast testing
    fn fast_params() -> Argon2Params {
        Argon2Params::new(8, 1, 1)
    }

    #[test]
    fn test_argon2id_output_length() {
        let deriver = Argon2id;
        let key = deriver.derive(b"password", b"saltsaltsaltsalt", &fast_params(), LEN32).unwrap();
        assert_key_length(&key, 32);
    }

    #[test]
    fn test_argon2id_deterministic() {
        let deriver = Argon2id;
        assert_password_deriver_deterministic(
            &deriver,
            b"password",
            b"saltsaltsaltsalt",
            &fast_params(),
            LEN32,
        );
    }

    #[test]
    fn test_argon2id_different_passwords_produce_different_keys() {
        let deriver = Argon2id;
        let key1 = deriver
            .derive(b"password1", b"saltsaltsaltsalt", &fast_params(), LEN32)
            .unwrap();
        let key2 = deriver
            .derive(b"password2", b"saltsaltsaltsalt", &fast_params(), LEN32)
            .unwrap();
        assert_different_keys(&key1, &key2);
    }

    #[test]
    fn test_argon2id_different_salts_produce_different_keys() {
        let deriver = Argon2id;
        let key1 = deriver.derive(b"password", b"saltsaltsaltsalt", &fast_params(), LEN32).unwrap();
        let key2 = deriver.derive(b"password", b"differentsaltstr", &fast_params(), LEN32).unwrap();
        assert_different_keys(&key1, &key2);
    }

    #[test]
    fn test_argon2id_variable_output_lengths() {
        let deriver = Argon2id;
        for length in [16, 32, 48, 64] {
            let ol = OutputLength::new(length);
            let key = deriver.derive(b"password", b"saltsaltsaltsalt", &fast_params(), ol).unwrap();
            assert_key_length(&key, length);
        }
    }

    #[test]
    fn test_argon2id_short_salt_returns_error() {
        // Argon2 requires salt >= 8 bytes (RFC 9106)
        let result = Argon2id.derive(b"password", b"short", &fast_params(), LEN32);
        assert!(matches!(result, Err(KdfError::Argon2InvalidParams { .. })));
    }

    // ========================================
    // Classification of argon2 errors
    // ========================================
    //
    // `classify` is tested directly: a real allocation failure cannot be caused reliably, because operating systems
    // that overcommit memory let large allocations succeed.

    fn b64_encoding_error() -> argon2::Error {
        match argon2::KeyId::from_b64("*") {
            Err(error @ argon2::Error::B64Encoding(_)) => error,
            other => panic!("expected a B64Encoding error, got {other:?}"),
        }
    }

    /// Asserts that `classify` turns `error` into `KdfError` with `message`, keeping `error` as its source.
    fn assert_classified(error: argon2::Error, is_expected: fn(&KdfError) -> bool, message: &str) {
        let kdf_error = classify(Err(error), &fast_params()).unwrap_err();
        assert!(is_expected(&kdf_error), "{kdf_error:?}");
        assert_eq!(kdf_error.to_string(), message);
        let source = std::error::Error::source(&kdf_error)
            .and_then(|source| source.downcast_ref::<argon2::Error>());
        assert_eq!(source, Some(&error));
    }

    macro_rules! invalid_params_cases {
        ($($name:ident: $error:expr;)*) => {$(
            #[test]
            fn $name() {
                assert_classified(
                    $error,
                    |error| matches!(error, KdfError::Argon2InvalidParams { .. }),
                    "Argon2id: invalid parameters",
                );
            }
        )*};
    }

    invalid_params_cases! {
        test_argon2id_reports_associated_data_too_long_as_invalid_params: argon2::Error::AdTooLong;
        test_argon2id_reports_invalid_algorithm_as_invalid_params: argon2::Error::AlgorithmInvalid;
        test_argon2id_reports_b64_encoding_as_invalid_params: b64_encoding_error();
        test_argon2id_reports_key_id_too_long_as_invalid_params: argon2::Error::KeyIdTooLong;
        test_argon2id_reports_memory_too_little_as_invalid_params: argon2::Error::MemoryTooLittle;
        test_argon2id_reports_memory_too_much_as_invalid_params: argon2::Error::MemoryTooMuch;
        test_argon2id_reports_output_too_short_as_invalid_params: argon2::Error::OutputTooShort;
        test_argon2id_reports_output_too_long_as_invalid_params: argon2::Error::OutputTooLong;
        test_argon2id_reports_password_too_long_as_invalid_params: argon2::Error::PwdTooLong;
        test_argon2id_reports_salt_too_short_as_invalid_params: argon2::Error::SaltTooShort;
        test_argon2id_reports_salt_too_long_as_invalid_params: argon2::Error::SaltTooLong;
        test_argon2id_reports_secret_too_long_as_invalid_params: argon2::Error::SecretTooLong;
        test_argon2id_reports_threads_too_few_as_invalid_params: argon2::Error::ThreadsTooFew;
        test_argon2id_reports_threads_too_many_as_invalid_params: argon2::Error::ThreadsTooMany;
        test_argon2id_reports_time_too_small_as_invalid_params: argon2::Error::TimeTooSmall;
        test_argon2id_reports_invalid_version_as_invalid_params: argon2::Error::VersionInvalid;
    }

    #[test]
    fn test_argon2id_reports_allocation_failure_as_out_of_memory_with_memory_cost() {
        assert_classified(
            argon2::Error::OutOfMemory,
            |error| matches!(error, KdfError::Argon2OutOfMemory { memory_kib: 8, .. }),
            "Argon2id: not enough memory for the memory cost of 8 KiB",
        );
    }

    #[test]
    fn test_argon2id_passes_success_through_classification() {
        assert!(classify(Ok(()), &fast_params()).is_ok());
    }
}
