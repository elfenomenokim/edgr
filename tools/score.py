"""Score a local answer key and archive. No network, no fixture downloads."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import subprocess
import sys

def normalize(text):
    return re.sub(r"[\W_]+", "", text.casefold())

def boundary(sample, text, end):
    """Allow a page number or running title. Match at least 40 normalized chars."""
    a, b = normalize(sample), normalize(text[-500:] if end else text[:500])
    if end:
        a, b = a[::-1], b[::-1]
    if not a:
        return False
    n = min(40, len(a))
    return any(0 <= b.find(a[i:i+n]) <= i+72 for i in range(min(40,len(a)-n)+1))

def evaluate(expected, state, text):
    if state != expected["state"]:
        return "missing" if state == "missing" else "wrong"
    if state == "missing":
        return "correct"
    if not text:
        return "missing"
    size = expected["length_without_spaces"]
    if (abs(len("".join(text.split()))-size) <= max(10, size * .05)
            and boundary(expected["start"], text, False) and boundary(expected["end"], text, True)):
        return "correct"
    return "wrong"

def includes(got, expected):
    if isinstance(expected,dict):
        return isinstance(got,dict) and all(includes(got.get(k),v) for k,v in expected.items() if k!="statement_row")
    return expected == got

def run(args):
    key=json.loads(Path(args.key).read_text())
    def invoke(command):
        p=subprocess.run([args.bin,"--offline",*command],capture_output=True)
        if p.returncode:
            print(p.stderr.decode().strip(),file=sys.stderr)
            return {}
        return json.loads(p.stdout)
    total={}
    for label in ["sections","figures"]:
        counts=Counter(correct=0,wrong=0,missing=0)
        original=counts.copy()
        references=counts.copy()
        if label=="sections":
            for r in key["filings"]:
                if args.only=="figures":continue
                name=r["ticker"]+r["form"].replace("/","")
                if args.results:
                    path=Path(args.results)/name
                    obj=json.loads(path.read_text()) if path.exists() else {}
                else:
                    command=["doc",r["ticker"],r["form"],"--accession",r["accession"]]
                    if args.html:command+=["--file",str(Path(args.html)/(r["accession"]+".htm"))]
                    obj=invoke(command)
                if "accession" in obj and obj["accession"]!=r["accession"]:obj={}
                for n,ex in r["sections"].items():
                    st=obj.get("section_status",{}).get(n,{}).get("state")
                    t=obj.get("sections",{}).get(n) or obj.get("section_pointers",{}).get(n,"")
                    outcome=evaluate(ex,st,t) if st else "missing"
                    if ex.get("method")=="reference":
                        status=obj.get("section_status",{}).get(n,{})
                        pointer=obj.get("section_pointers",{}).get(n,"")
                        # Some keys store only the first 300 characters of the pointer.
                        expected=normalize(ex["pointer"])
                        if outcome=="correct" and not (status.get("method")=="reference"
                                and status.get("source")==ex["source"] and expected
                                and normalize(pointer).startswith(expected)):
                            outcome="wrong"
                        references[outcome]+=1
                    counts[outcome]+=1
                    # Legacy keys grade the sentence itself, not the referenced text.
                    source=obj.get("section_pointers",{}).get(n)
                    before=evaluate(ex,"pointer",source) if source and ex["state"]=="pointer" else outcome
                    original[before]+=1
                    if args.details and outcome!="correct":
                        print(name,n,outcome,st,ex["state"],len("".join(t.split())),ex.get("length_without_spaces"),repr(t[:45]),repr(t[-52:]),file=sys.stderr)
        else:
            if args.only=="sections":continue
            for r in key["companies"]:
                obj=invoke(["financials",r["ticker"],"--years","5","--quarters","8"])
                for table in ("annual","quarterly"):
                    for metric,entries in r[table].items():
                        by_end={v["end"]:v for v in obj.get(table,{}).get(metric,[])}
                        for ex in entries:
                            got=by_end.get(ex["end"])
                            outcome=("missing" if not got else "correct"
                                     if includes(got,ex) and bool(got.get("derived"))==bool(ex.get("derived")) else "wrong")
                            counts[outcome]+=1
                            if args.details and outcome!="correct":
                                print(r["ticker"],metric,ex["end"],outcome,got,ex,file=sys.stderr)
        if counts.total():total[label]=dict(counts)
        if label=="sections" and original!=counts:total["retained_pointer_sentences"]=dict(original)
        if references.total():total["references"]=dict(references)
    print(json.dumps(total))

if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("key")
    parser.add_argument("--bin",default="target/release/edgr")
    parser.add_argument("--only", choices=["sections","figures"])
    parser.add_argument("--html",help="Directory of accession.htm files")
    parser.add_argument("--results",help="Use previously extracted JSON for the section comparison")
    parser.add_argument("--details",action="store_true")
    run(parser.parse_args())
