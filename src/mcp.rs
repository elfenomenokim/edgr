//! Newline-delimited JSON-RPC. No file arguments, arbitrary URLs or watch writes.
use crate::*;
use std::io::BufRead;
fn catalog() -> Vec<V> {
    [
 ("map","Resolve a SEC symbol or CIK.","ticker",""),
 ("filings","List a company's recent submissions.","ticker","type since"),
 ("search","Search SEC full text.","query","forms since until page"),
 ("facts","Inspect a company concept, including discontinued tags.","ticker concept",""),
 ("financials","Read annual and discrete quarterly figures.","ticker","years quarters"),
 ("statements","Read standardized statements with sources and TTM.","ticker","years quarters"),
 ("compare","Compare a metric for comma-separated tickers.","metric tickers","period limit"),
 ("doc","Read selected filing sections. Use comma-separated names.","ticker form sections","accession"),
 ("events","Read 8-K items; request earnings for Exhibit 99.1.","ticker","earnings accession"),
 ("insider","Read a Form 3, 4 or 5.","ticker","form accession limit"),
 ("holdings","Read a manager's 13F positions and changes.","ticker","accession"),
 ("nport","Read fund holdings by registrant CIK.","ticker","series accession"),
 ("feed","Read the current SEC filing feed.","","form limit"),
 ("markdown","Read a filing's primary document as Markdown.","ticker","form accession")
 ].into_iter().map(|(name,description,required,optional)|{
 let keys=required.split_whitespace().collect::<Vec<_>>();let mut p=json!({});
 for k in required.split_whitespace().chain(optional.split_whitespace()){
 p[k]=match k{"limit"|"years"|"quarters"|"page"=>json!({"type":"integer","minimum":0}),"earnings"=>json!({"type":"boolean"}),_=>json!({"type":"string","minLength":1})}
 }
 p["fields"]=json!({"type":"string","description":"Optional comma-separated top-level output keys."});
 json!({"name":format!("edgr_{name}"),"description":description,"inputSchema":{"type":"object","properties":p,"required":keys,"additionalProperties":false},"annotations":{"readOnlyHint":true}})
 }).collect()
}
fn call(sec: &Sec, p: &V) -> Result<V> {
    let tool = catalog()
        .into_iter()
        .find(|v| v["name"] == p["name"])
        .context("unknown tool")?;
    let name = s(&tool["name"])
        .strip_prefix("edgr_")
        .context("invalid tool")?;
    let props = &tool["inputSchema"];
    let args = &p["arguments"];
    ensure!(
        args.is_null() || args.is_object(),
        "expected argument object"
    );
    for k in arr(&props["required"]) {
        ensure!(!args[s(k)].is_null(), "missing argument: {k}")
    }
    let mut cmd = vec!["edgr".to_string(), name.to_owned()];
    for (key, _) in fields(&props["properties"]) {
        let Some(v) = args.get(key) else { continue };
        let value = match s(&props["properties"][key]["type"]) {
            "integer" => v
                .as_u64()
                .context("expected an unsigned integer")?
                .to_string(),
            "boolean" => {
                if v.as_bool().context("expected a boolean")? {
                    cmd.push(format!("--{key}"))
                }
                continue;
            }
            _ => v
                .as_str()
                .filter(|v| !v.is_empty() && !v.starts_with('-'))
                .context("expected nonempty text, not a CLI option")?
                .to_owned(),
        };
        if matches!(key.as_str(), "ticker" | "metric" | "tickers" | "query")
            || key == "form" && matches!(name, "doc" | "markdown")
        {
            cmd.push(value)
        } else {
            cmd.push(format!("--{key}={value}"))
        }
    }
    for (key, _) in fields(args) {
        ensure!(
            !props["properties"][key].is_null(),
            "unsupported argument: {key}"
        )
    }
    let cli = Cli::try_parse_from(cmd)?;
    let mut result = execute(sec, cli.cmd)?;
    if !cli.fields.is_empty()
        && let Some(o) = result.as_object_mut()
    {
        o.retain(|k, _| cli.fields.contains(k))
    }
    Ok(result)
}
fn rpc(sec: &Sec, line: &str) -> Option<V> {
    let req: V = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            );
        }
    };
    let id = req.get("id")?;
    let params = &req["params"];
    let result = match s(&req["method"]) {
        "initialize" => {
            let version = match s(&params["protocolVersion"]) {
                "2024-11-05" | "2025-03-26" | "2025-11-25" => s(&params["protocolVersion"]),
                _ => "2025-06-18",
            };
            json!({"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":{"name":"edgr","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => json!({"tools":catalog()}),
        "tools/call" => match call(sec, params) {
            Ok(data) => {
                json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data,"isError":false})
            }
            Err(e) => json!({"content":[{"type":"text","text":format!("{e:#}")}],"isError":true}),
        },
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}}),
            );
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
pub fn serve(sec: &Sec) -> Result<()> {
    for line in io::stdin().lock().lines() {
        if let Some(v) = rpc(sec, &line?) {
            emit(&v, true)?;
            io::stdout().flush()?
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_files_and_writes() {
        let sec = Sec::new(true);
        assert!(call(&sec,&json!({"name":"edgr_doc","arguments":{"ticker":"A","sections":"item_1","form":"10-K","file":"path"}})).unwrap_err().to_string().contains("unsupported argument"));
        assert!(call(&sec, &json!({"name":"edgr_follow"})).is_err());
        assert!(rpc(&sec, r#"{"method":"notifications/initialized"}"#).is_none())
    }
}
