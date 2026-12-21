pub fn escape_sql_identifier(table_name: &str) -> String {
    format!("\"{}\"", table_name.replace("\"", "\"\""))
}

pub fn escape_sql_literal(value: &str) -> String {
    format!("'{}'", value.replace("'", "''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_identifiers_and_literals_with_their_own_delimiters() {
        assert_eq!(escape_sql_identifier("a\"b'c"), "\"a\"\"b'c\"");
        assert_eq!(escape_sql_literal("a\"b'c"), "'a\"b''c'");
        assert_eq!(escape_sql_identifier("select"), "\"select\"");
        assert_eq!(escape_sql_literal(""), "''");
    }
}
