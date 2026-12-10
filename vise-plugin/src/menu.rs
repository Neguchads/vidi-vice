pub fn is_open() -> bool {
    false
}

pub fn toast(text: String) {
    if !text.is_empty() {
        crate::note!("prone: {text}");
    }
}
