pub fn base_form(form_type: &str) -> String {
    let upper = form_type.to_uppercase();
    upper.strip_suffix("/A").unwrap_or(&upper).replace('/', "-")
}
