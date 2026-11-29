use super::*;

#[test]
fn numbers_escaped_names_and_depth_have_one_document_meaning() {
    let bytes =
        br#"{"integer":-3,"unsigned":14,"rate":0.5,"flag":true,"text":"a\nb","rest":[null]}"#;
    assert_eq!(
        read_unique(bytes).unwrap(),
        serde_json::from_slice::<Value>(bytes).unwrap()
    );
    assert!(read_unique(br#"{"key":1,"\u006bey":2}"#).is_err());
    for (open, close) in [("[", "]"), ("{\"value\":", "}")] {
        let doc = |depth| format!("{}0{}", open.repeat(depth), close.repeat(depth));
        assert!(read_unique(doc(64).as_bytes()).is_ok());
        assert!(read_unique(doc(65).as_bytes())
            .unwrap_err()
            .to_string()
            .contains("64"));
    }
    assert!(read_unique(b"true false").is_err());
}
