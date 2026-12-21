pub struct QueryMetadata {
    pub endpoint: String,
    pub paginate: Option<usize>,
}

pub fn extract_query_metadata(query: &str) -> anyhow::Result<QueryMetadata> {
    let re = regex::Regex::new(r"^#\s*([^:]+)\s*:\s*(.+)").unwrap();

    let mut endpoint = None;
    let mut paginate = None;
    for line in query.lines() {
        if let Some(caps) = re.captures(line) {
            let value = caps.get(2).unwrap().as_str().to_string();

            match caps[1].to_lowercase().as_str() {
                "endpoint" => {
                    endpoint = Some(value);
                }
                "paginate" => {
                    paginate = Some(value.parse()?);
                }
                _ => {}
            }
        }
    }

    let endpoint =
        endpoint.ok_or_else(|| anyhow::anyhow!("Failed to extract endpoint from query"))?;

    Ok(QueryMetadata { endpoint, paginate })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_metadata_case_insensitively_and_ignores_other_comments() {
        let metadata = extract_query_metadata(
            "# Title: Example\n# ENDPOINT: https://example.org:8443/sparql\n# Paginate: 25\nSELECT * WHERE {}",
        )
        .unwrap();
        assert_eq!(metadata.endpoint, "https://example.org:8443/sparql");
        assert_eq!(metadata.paginate, Some(25));
    }

    #[test]
    fn pagination_is_optional_but_endpoint_is_required() {
        let metadata = extract_query_metadata("# Endpoint: https://example.org/sparql").unwrap();
        assert_eq!(metadata.paginate, None);
        assert!(extract_query_metadata("# Paginate: 25\nSELECT * WHERE {}").is_err());
    }

    #[test]
    fn rejects_invalid_page_sizes() {
        assert!(
            extract_query_metadata("# Endpoint: https://example.org/sparql\n# Paginate: abc")
                .is_err()
        );
    }
}
