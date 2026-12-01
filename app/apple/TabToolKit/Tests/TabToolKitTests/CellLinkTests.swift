import Foundation
import Testing
@testable import TabToolKit

@Test(arguments: [
    ("https://example.com", "https://example.com"),
    ("http://example.com/a?b=1#c", "http://example.com/a?b=1#c"),
    ("  https://example.com/path \n", "https://example.com/path"),
    ("HTTPS://Example.com", "HTTPS://Example.com"),
])
func cellLinkFindsWholeCellAddresses(text: String, expected: String) {
    #expect(CellLink.url(in: text)?.absoluteString == expected)
}

@Test(arguments: [
    "", "example.com", "www.example.com", "ftp://example.com", "mailto:a@example.com",
    "file:///etc/hosts", "javascript:alert(1)", "https://", "http:///path",
    "see https://example.com", "https://example.com and more", "https://exa mple.com",
])
func cellLinkRejectsOtherText(text: String) {
    #expect(CellLink.url(in: text) == nil)
}
