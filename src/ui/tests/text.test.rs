use super::*;

#[test]
fn wrap_breaks_on_words_and_splits_long_words() {
    assert_eq!(wrap("uno dos tres", 7), ["uno dos", "tres"]);
    assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
    assert_eq!(wrap("", 4), [""]);
}
