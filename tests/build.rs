use std::{fs, path::Path, process::Command};

use duckdb::Connection;
use mockito::Server;
use serde_json::{Value, json};
use spargebra::{Query, SparqlParser, algebra::GraphPattern};
use tempfile::{TempDir, tempdir};

fn project() -> std::io::Result<TempDir> {
    let dir = tempdir()?;
    fs::create_dir_all(dir.path().join("queries/layer1"))?;
    fs::create_dir_all(dir.path().join("queries/layer2"))?;
    Ok(dir)
}

fn build(root: &Path, args: &[&str]) -> anyhow::Result<Value> {
    let output = Command::new(env!("CARGO_BIN_EXE_tabulae"))
        .current_dir(root)
        .env("NO_PROXY", "127.0.0.1")
        .args(["--dist-dir", "output", "build"])
        .args(args)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let manifest = fs::read(root.join("output/manifest.json"))?;
    Ok(serde_json::from_slice(&manifest)?)
}

fn results(bindings: Value) -> String {
    json!({
        "head": {"vars": ["id", "label"]},
        "results": {"bindings": bindings}
    })
    .to_string()
}

fn row(id: i64, label: &str) -> Value {
    json!({
        "id": {"type": "literal", "datatype": "http://www.w3.org/2001/XMLSchema#integer", "value": id.to_string()},
        "label": {"type": "literal", "value": label}
    })
}

#[test]
fn builds_both_layers_from_paginated_results() -> anyhow::Result<()> {
    let dir = project()?;
    let root = dir.path();
    let mut server = Server::new();
    let mut page = |offset, bindings| {
        server.mock("POST", "/sparql")
            .match_header("content-type", "application/sparql-query")
            .match_header("accept", "application/sparql-results+json")
            .match_request(move |request| {
                let body = request.utf8_lossy_body().unwrap();
                matches!(SparqlParser::new().parse_query(&body),
                    Ok(Query::Select { pattern: GraphPattern::Slice { start, length: Some(2), .. }, .. })
                        if start == offset)
            })
            .with_body(results(bindings))
            .create()
    };
    let first = page(0, json!([row(1, "a"), row(2, "b")]));
    let mut missing_label = row(3, "");
    missing_label.as_object_mut().unwrap().remove("label");
    let last = page(2, json!([missing_label]));
    let query = format!(
        "# Endpoint: {}/sparql\n# Paginate: 2\nSELECT ?id ?label WHERE {{ ?id <urn:label> ?label }} ORDER BY ?id",
        server.url()
    );
    let sql = "SELECT id, upper(label) AS name FROM items WHERE label IS NOT NULL ORDER BY id DESC";
    fs::write(root.join("queries/layer1/items.rq"), &query)?;
    fs::write(root.join("queries/layer2/named.sql"), sql)?;

    let manifest = build(root, &[])?;
    first.assert();
    last.assert();
    let output = root.join("output");
    let tables = manifest["tables"].as_array().unwrap();
    assert_eq!(tables.len(), 2);
    let items = tables.iter().find(|t| t["name"] == "items").unwrap();
    assert_eq!(items["collection"], "layer1");
    assert_eq!(items["query"], query);
    assert_eq!(items["num_rows"], 3);
    let id = &items["columns"][0];
    assert_eq!(id["column_name"], "id");
    assert_eq!(id["column_type"], "BIGINT");
    assert_eq!(id["min"], "1");
    assert_eq!(id["max"], "3");
    assert_eq!(id["exact_unique"], 3);
    assert_eq!(items["columns"][1]["exact_unique"], 2);
    let named = tables.iter().find(|t| t["name"] == "named").unwrap();
    assert_eq!(named["collection"], "layer2");
    assert_eq!(named["query"], sql);
    assert_eq!(named["num_rows"], 2);

    assert_eq!(
        fs::read_to_string(output.join("layer1/items.csv"))?,
        "id,label\n1,a\n2,b\n3,\n"
    );
    assert_eq!(
        fs::read_to_string(output.join("layer2/named.tsv"))?,
        "id\tname\n2\tB\n1\tA\n"
    );
    for (table, path) in [(items, "layer1/items"), (named, "layer2/named")] {
        for ext in ["csv", "tsv", "parquet"] {
            let file = output.join(path).with_extension(ext);
            assert_eq!(table["sizes"][ext], fs::metadata(file)?.len());
        }
    }
    let db = Connection::open(output.join("layer2.duckdb"))?;
    let parquet = output.join("layer2/named.parquet");
    let values: String = db.query_row(
        "SELECT string_agg(id || name, ',' ORDER BY id) FROM read_parquet(?)",
        [parquet.to_str().unwrap()],
        |r| r.get(0),
    )?;
    assert_eq!(values, "1A,2B");
    Ok(())
}

#[test]
fn skips_unchanged_queries_forces_refresh_and_removes_deleted_tables() -> anyhow::Result<()> {
    let dir = project()?;
    let root = dir.path();
    let mut server = Server::new();
    let query = format!(
        "# Endpoint: {}/sparql\nSELECT ?id ?label WHERE {{ ?id <urn:label> ?label }}",
        server.url()
    );
    let old = root.join("queries/layer1/old.rq");
    fs::write(&old, &query)?;
    fs::write(root.join("queries/layer1/keep.rq"), &query)?;
    let initial = server
        .mock("POST", "/sparql")
        .match_body(query.as_str())
        .with_body(results(json!([row(1, "first")])))
        .expect(2)
        .create();
    build(root, &[])?;
    initial.assert();
    initial.remove();

    let unrelated = root.join("dist/layer1/old.csv");
    fs::create_dir_all(root.join("dist/layer1"))?;
    fs::write(&unrelated, "unrelated")?;
    fs::remove_file(old)?;
    let manifest = build(root, &[])?;
    assert_eq!(manifest["tables"].as_array().unwrap().len(), 1);
    assert_eq!(manifest["tables"][0]["name"], "keep");
    for ext in ["csv", "tsv", "parquet"] {
        assert!(!root.join("output/layer1/old").with_extension(ext).exists());
    }
    assert_eq!(fs::read_to_string(unrelated)?, "unrelated");
    let refresh = server
        .mock("POST", "/sparql")
        .with_body(results(json!([row(2, "updated")])))
        .create();
    build(root, &["--force"])?;
    refresh.assert();
    assert_eq!(
        fs::read_to_string(root.join("output/layer1/keep.csv"))?,
        "id,label\n2,updated\n"
    );
    Ok(())
}
