#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_is_allowed() {
        let request = Request::get("http://127.0.0.1:9/a.png")
            .body(AsyncBody::empty())
            .unwrap();
        let error = get(&WebClient::new().agent, &request).unwrap_err();
        assert!(matches!(error, ureq::Error::RequireHttpsOnly(_)), "{error}");
    }
}
