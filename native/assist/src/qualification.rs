//! Optional compile-time disposable-service profile. No runtime trust override.
pub const ORIGIN: &str = match option_env!("PALISADE_ASSIST_BUILD_ORIGIN") {
    Some(origin) => origin,
    None => "https://palisade.onyxops.org",
};
const PIN: Option<&str> = option_env!("PALISADE_ASSIST_BUILD_ISSUER");
const NAMESPACE: Option<&str> = option_env!("PALISADE_ASSIST_BUILD_NAMESPACE");
const PRODUCTION_ORIGIN: &str = "https://palisade.onyxops.org";
/// Production Assist issuer (project-palisade #47), pinned through the signed release.
/// SHA-256 of the raw Ed25519 public key served at /api/v1/assist/issuer.
pub const RELEASE_ISSUER_FINGERPRINT: &str =
    "643a508cea7f1469218636fba09ee160ac1ab5f66710729f4d73823ddaf83e9e";
/// A production build with Assist: the production origin, no qualification pin or
/// namespace, and the `production-assist` feature selected by production packaging.
pub fn production_assist() -> bool {
    cfg!(feature = "production-assist")
        && ORIGIN == PRODUCTION_ORIGIN
        && PIN.is_none()
        && NAMESPACE.is_none()
}
/// Native endpoint, capture and (with the Cargo features) input may run: either an
/// isolated qualification build or a production Assist build.
pub fn native_enabled() -> bool {
    match namespace() {
        Ok(Some(_)) => true,
        Ok(None) => production_assist(),
        Err(_) => false,
    }
}
pub fn target() -> Result<(&'static str, u16), &'static str> {
    validate(ORIGIN, PIN, NAMESPACE)
}
fn validate<'a>(
    origin: &'a str,
    pin: Option<&str>,
    namespace: Option<&str>,
) -> Result<(&'a str, u16), &'static str> {
    if origin == "https://palisade.onyxops.org" {
        return if pin.is_none() && namespace.is_none() {
            Ok(("palisade.onyxops.org", 443))
        } else {
            Err("invalid-build-profile")
        };
    }
    let pin = pin.ok_or("invalid-build-profile")?;
    let namespace = namespace.ok_or("invalid-build-profile")?;
    if pin.len() != 64
        || !pin
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        || !(3..=32).contains(&namespace.len())
        || !namespace.as_bytes()[0].is_ascii_lowercase()
        || !namespace
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        return Err("invalid-build-profile");
    }
    let target = origin
        .strip_prefix("https://")
        .ok_or("invalid-build-profile")?;
    let (host, port) = match target.split_once(':') {
        Some((host, port)) => (
            host,
            port.parse::<u16>().map_err(|_| "invalid-build-profile")?,
        ),
        None => (target, 443),
    };
    if host.is_empty()
        || host.len() > 253
        || host.trim_end_matches('.') == "palisade.onyxops.org"
        || port == 0
        || !host
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.' || c == b'-')
    {
        return Err("invalid-build-profile");
    }
    Ok((host, port))
}
pub fn issuer_pin() -> Result<Option<&'static str>, &'static str> {
    target()?;
    Ok(PIN)
}
pub fn namespace() -> Result<Option<&'static str>, &'static str> {
    target()?;
    Ok(NAMESPACE)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qualification_requires_separate_origin_independent_pin_and_private_namespace() {
        let pin = "a".repeat(64);
        assert_eq!(
            validate(
                "https://fixture.example:8443",
                Some(&pin),
                Some("acceptance-v1")
            ),
            Ok(("fixture.example", 8443))
        );
        for origin in [
            "http://fixture.example",
            "https://palisade.onyxops.org",
            "https://palisade.onyxops.org.",
            "https://fixture.example/path",
            "https://user@fixture.example",
            "https://fixture.example:0",
        ] {
            assert!(validate(origin, Some(&pin), Some("acceptance-v1")).is_err());
        }
        assert!(validate("https://fixture.example", None, Some("acceptance-v1")).is_err());
        assert!(validate(PRODUCTION_ORIGIN, Some(&pin), None).is_err());
        assert!(validate(PRODUCTION_ORIGIN, None, Some("acceptance-v1")).is_err());
        assert!(validate("https://fixture.example", Some(&pin), Some("../Assist")).is_err());
        assert!(
            validate(
                "https://fixture.example",
                Some("not-a-pin"),
                Some("acceptance-v1")
            )
            .is_err()
        );
    }
    #[test]
    fn release_issuer_is_a_lowercase_sha256() {
        assert_eq!(RELEASE_ISSUER_FINGERPRINT.len(), 64);
        assert!(
            RELEASE_ISSUER_FINGERPRINT
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        );
    }
    #[test]
    fn production_assist_follows_the_feature_on_the_production_origin() {
        assert_eq!(production_assist(), cfg!(feature = "production-assist"));
        assert_eq!(native_enabled(), cfg!(feature = "production-assist"));
    }
}
