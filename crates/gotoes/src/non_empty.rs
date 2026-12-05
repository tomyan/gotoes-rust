//! Go's empty string read as no value. Go cannot tell an absent string from
//! an empty one, so where Go reads `""` as "not given" this crate reads it
//! as `None`.

/// `value`, or `None` when it is empty.
pub(crate) fn non_empty(value: String) -> Option<String> {
    Some(value).filter(|value| !value.is_empty())
}

/// A value that was given: present and not empty.
pub(crate) fn given(value: Option<&str>) -> Option<&str> {
    value.filter(|value| !value.is_empty())
}
