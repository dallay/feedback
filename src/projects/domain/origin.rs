use url::Url;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ExactOrigin<'a>(&'a str);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct InvalidOrigin;

impl<'a> ExactOrigin<'a> {
    pub(crate) fn parse(value: &'a str) -> Result<Self, InvalidOrigin> {
        let url = Url::parse(value).map_err(|_| InvalidOrigin)?;
        if !matches!(url.scheme(), "http" | "https")
            || url.host_str().is_none()
            || url.host_str().is_some_and(|host| host.contains('*'))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.path() != "/"
            || url.query().is_some()
            || url.fragment().is_some()
            || url.origin().ascii_serialization() != value
        {
            return Err(InvalidOrigin);
        }
        Ok(Self(value))
    }

    pub(crate) const fn as_str(self) -> &'a str {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_exact_canonical_http_origins_are_accepted() {
        for origin in [
            "https://customer.example",
            "http://localhost:3000",
            "https://[::1]:8443",
        ] {
            assert_eq!(ExactOrigin::parse(origin).unwrap().as_str(), origin);
        }
        for invalid in [
            "customer.example",
            " https://customer.example",
            "https://Customer.example",
            "https://customer.example/",
            "https://customer.example/page",
            "https://customer.example?source=docs",
            "https://customer.example#install",
            "https://user@customer.example",
            "https://customer.example:443",
            "https://*.customer.example",
            "ftp://customer.example",
        ] {
            assert_eq!(ExactOrigin::parse(invalid), Err(InvalidOrigin), "{invalid}");
        }
    }
}
