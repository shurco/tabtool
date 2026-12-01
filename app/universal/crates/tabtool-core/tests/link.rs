use tabtool_core::cell_link;

#[test]
fn whole_cell_addresses_are_links() {
    for (text, expected) in [
        ("https://example.com", "https://example.com"),
        ("http://example.com/a?b=1#c", "http://example.com/a?b=1#c"),
        ("  https://example.com/path \n", "https://example.com/path"),
        ("HTTPS://Example.com", "HTTPS://Example.com"),
        (
            "https://user@example.com:8080/x",
            "https://user@example.com:8080/x",
        ),
        ("http://[::1]:8000/", "http://[::1]:8000/"),
        ("http://[::1]/", "http://[::1]/"),
    ] {
        assert_eq!(cell_link(text), Some(expected), "{text:?}");
    }
}

#[test]
fn other_text_is_not_a_link() {
    for text in [
        "",
        "example.com",
        "www.example.com",
        "ftp://example.com",
        "mailto:a@example.com",
        "file:///etc/hosts",
        "javascript:alert(1)",
        "https://",
        "http:///path",
        "https://:80/",
        "see https://example.com",
        "https://example.com and more",
        "https://exa mple.com",
    ] {
        assert_eq!(cell_link(text), None, "{text:?}");
    }
}
