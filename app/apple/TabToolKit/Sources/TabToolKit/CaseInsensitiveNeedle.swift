/// A query for case-insensitive "contains", prepared once and tested against
/// many cells from any thread.
///
/// Text is compared lowercased, like the Rust port. An ASCII query is matched
/// on the UTF-8 bytes with ASCII case folding and allocates nothing; any other
/// query lowercases each cell.
struct CaseInsensitiveNeedle: Sendable {
    private let folded: String
    private let ascii: [UInt8]?

    init(_ query: String) {
        folded = query.lowercased()
        ascii = query.utf8.allSatisfy { $0 < 0x80 } ? Array(folded.utf8) : nil
    }

    func isFound(in text: String) -> Bool {
        guard let ascii else { return text.lowercased().contains(folded) }
        if ascii.isEmpty { return true }
        var text = text
        return text.withUTF8 { bytes in
            guard bytes.count >= ascii.count else { return false }
            let first = ascii[0]
            for start in 0...(bytes.count - ascii.count) where Self.lower(bytes[start]) == first {
                var offset = 1
                while offset < ascii.count, Self.lower(bytes[start + offset]) == ascii[offset] { offset += 1 }
                if offset == ascii.count { return true }
            }
            return false
        }
    }

    private static func lower(_ byte: UInt8) -> UInt8 {
        byte &- 65 < 26 ? byte | 0x20 : byte
    }
}
