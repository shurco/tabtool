//! Web links in cells, matching `CellLink` in the Apple app.

/// The address when the whole cell, without surrounding whitespace, is one
/// `http` or `https` URL with a host; `None` otherwise.
///
/// Text around the address or whitespace inside it makes the cell plain text,
/// so a sentence that mentions a link never opens on a click.
pub fn cell_link(text: &str) -> Option<&str> {
    let candidate = text.trim();
    let scheme_end = candidate.find("://")?;
    let scheme = &candidate[..scheme_end];
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    if candidate.contains(char::is_whitespace) {
        return None;
    }
    let rest = &candidate[scheme_end + 3..];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host_and_port = authority.rsplit('@').next().unwrap_or_default();
    // An IPv6 host keeps its brackets; any other host ends at the port.
    let host = match host_and_port.find(']') {
        Some(end) => &host_and_port[..=end],
        None => host_and_port.split(':').next().unwrap_or_default(),
    };
    (!host.is_empty()).then_some(candidate)
}
