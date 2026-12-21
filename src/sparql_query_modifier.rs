use spargebra::{Query, SparqlParser, algebra::GraphPattern};

pub fn rewrite_query_limit_offset(
    query_str: &str,
    new_limit: usize,
    new_offeset: usize,
) -> anyhow::Result<Query> {
    let mut query = SparqlParser::new().parse_query(query_str)?;

    match &mut query {
        Query::Select { pattern, .. } => match pattern {
            GraphPattern::Slice { length, start, .. } => {
                *length = Some(new_limit);
                *start = new_offeset;
            }
            GraphPattern::Project { .. } | GraphPattern::Distinct { .. } => {
                *pattern = GraphPattern::Slice {
                    length: Some(new_limit),
                    start: new_offeset,
                    inner: Box::new(pattern.clone()),
                };
            }
            _ => {
                return Err(anyhow::anyhow!("Unsupported graph pattern type"));
            }
        },
        _ => {
            return Err(anyhow::anyhow!("Unsupported query type"));
        }
    }

    Ok(query)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_or_replaces_only_the_outer_limit_and_offset() {
        for select in [
            "SELECT ?s WHERE { ?s ?p ?o }",
            "SELECT DISTINCT ?s WHERE { ?s ?p ?o } ORDER BY ?s",
            "SELECT ?s WHERE { { SELECT ?s WHERE { ?s ?p ?o } LIMIT 1 } }",
        ] {
            let expected = SparqlParser::new()
                .parse_query(&format!("{select} LIMIT 10 OFFSET 20"))
                .unwrap();
            for suffix in ["", " LIMIT 5", " OFFSET 3", " LIMIT 5 OFFSET 3"] {
                let query =
                    rewrite_query_limit_offset(&format!("{select}{suffix}"), 10, 20).unwrap();
                assert_eq!(query, expected, "{select}{suffix}");
            }
        }
    }

    #[test]
    fn rejects_malformed_and_non_select_queries() {
        assert!(rewrite_query_limit_offset("SELECT", 10, 0).is_err());
        assert!(rewrite_query_limit_offset("ASK { ?s ?p ?o }", 10, 0).is_err());
    }
}
