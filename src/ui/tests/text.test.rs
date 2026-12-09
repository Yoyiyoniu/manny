use super::*;

#[test]
fn wrap_breaks_on_words_and_splits_long_words() {
    assert_eq!(wrap("uno dos tres", 7), ["uno dos", "tres"]);
    assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
    assert_eq!(wrap("", 4), [""]);
}

#[test]
fn wrap_code_breaks_on_spaces_with_hanging_indent() {
    assert_eq!(wrap_code("│ └── repo/  # Repository implementations", 30), ["│ └── repo/  # Repository", "      implementations"]);
    assert_eq!(wrap_code("description: Android Kotlin", 16), ["description:", "Android Kotlin"]);
    assert_eq!(wrap_code("  aa bb cc dd ee", 7), ["  aa bb", "  cc dd", "  ee"]);
    assert_eq!(wrap_code("abcdefghij", 4), ["abcd", "efgh", "ij"]);
    assert_eq!(wrap_code("", 4), [""]);
}
