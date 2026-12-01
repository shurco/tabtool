import Foundation

/// Finds the web link a cell holds.
public enum CellLink {
    /// The URL when the whole cell, without surrounding whitespace, is one
    /// `http` or `https` address with a host; `nil` otherwise.
    ///
    /// Text around the address or whitespace inside it makes the cell plain
    /// text, so a sentence that mentions a link never opens on a click.
    public static func url(in text: String) -> URL? {
        let candidate = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let lowered = candidate.prefix(8).lowercased()
        guard lowered.hasPrefix("http://") || lowered.hasPrefix("https://"),
              !candidate.contains(where: \.isWhitespace),
              let url = URL(string: candidate),
              let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https",
              let host = url.host(), !host.isEmpty else {
            return nil
        }
        return url
    }
}
