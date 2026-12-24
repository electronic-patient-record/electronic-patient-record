#!/usr/bin/env python3
"""Generate spec/data-quality/dictionary.md: every field a person writes into a patient's record (task DX-5).

    python3 scripts/generate-data-dictionary.py          # write the page
    python3 scripts/generate-data-dictionary.py --check  # exit 1 if it is out of date (the docs job)

It joins the service's API document (openapi.json: type, allowed words, meaning) with the hand-written dictionary
(src/data_dictionary.tsv: what absence means, which rules apply). That no field is missing from the dictionary is not
checked here: the service's tests/data_dictionary_census.rs does that.
"""
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SERVICE = ROOT / "electronic-patient-record-service-with-rust"
OUT = ROOT / "spec" / "data-quality" / "dictionary.md"
API = "../../electronic-patient-record-service-with-rust"

HEAD = """# Data dictionary

Every field that a person writes into a patient's record: what it means, what it means when it is absent, and which rules
apply. **Generated** by [`scripts/generate-data-dictionary.py`](../../scripts/generate-data-dictionary.py) from the
[API document]({api}/openapi.json) and the [hand-written dictionary]({api}/src/data_dictionary.tsv): change those, not this
page. A new field with no line there fails the service's tests (DX-5).

**Written by engineers. No clinician or data owner has reviewed a meaning, and no field has an owner yet** (OQ-DQ1).

- **Needed** is "yes" where a record without the field is refused. Other fields may be needed by a rule, as the page says.
- **Rules** are those of the [catalogue](rules.csv), which is not complete. "none" means that no rule there names the field;
  its type and allowed words are still checked.
- A code system is named where one is fixed. SNOMED CT codes are checked for their shape only, not looked up.
- **Not here:** what the service adds to each record (its id, version, author and time of writing), a patient's photo, steps
  and answers that change a record (a referral's steps, an amendment, a merge), and what arrives by HL7, which becomes the
  same fields.

{count} fields in {records} records.
"""


def resolve(schemas, schema):
    while "$ref" in schema:
        schema = schemas[schema["$ref"].rsplit("/", 1)[1]]
    return schema


def find(schemas, name):
    """The schema of a field as written where it is held, and as it is once a reference is followed."""
    parts = name.split(".")
    at = schemas[parts[0]]
    for part in parts[1:]:
        at = at.get("items", at)["properties"][part]
    return at, resolve(schemas, at)


def kind(held, schema):
    if "$ref" in held:
        name = held["$ref"].rsplit("/", 1)[1]
        return f"[{name}](#{name.lower()})"
    items = schema.get("items", schema)
    words = [w for w in items.get("enum", []) if w is not None]
    types = schema.get("type", [])
    types = [t for t in ([types] if isinstance(types, str) else types) if t != "null"]
    if words:
        said = ", ".join(f"`{w}`" for w in words)
        return f"list of {said}" if "array" in types else said
    if types == ["array"]:
        inner = items.get("type", "object")
        return "list of " + {"string": "text", "object": "groups"}.get(inner, str(inner))
    named = {"string": "text", "boolean": "true or false", "integer": "whole number", "object": "group"}
    said = " or ".join(named.get(t, t) for t in types) or "any"
    return f"{said}, up to {schema['maxLength']} characters" if "maxLength" in schema else said


def cell(text):
    return text.replace("|", "\\|").replace("\n", " ")


def generate():
    schemas = json.loads((SERVICE / "openapi.json").read_text())["components"]["schemas"]
    lines = (SERVICE / "src" / "data_dictionary.tsv").read_text().splitlines()[1:]
    records = {}
    for line in lines:
        name, _, absent, rules = line.split("\t")
        records.setdefault(name.split(".")[0], []).append((name, absent, rules))
    out = [HEAD.format(api=API, count=len(lines), records=len(records))]
    for record in sorted(records):
        out.append(f"\n## {record}\n")
        about = schemas[record].get("description")
        if about:
            out.append(f"{about}\n")
        out.append("| Field | Type or words | Needed | Meaning | When absent | Rules |")
        out.append("|---|---|---|---|---|---|")
        for name, absent, rules in records[record]:
            held, schema = find(schemas, name)
            meaning = held.get("description") or schema.get("description", "")
            must = absent == "-"
            out.append(
                f"| `{name.split('.', 1)[1]}` | {cell(kind(held, schema))} | {'yes' if must else 'no'} | {cell(meaning)} "
                f"| {'' if must else cell(absent)} | {rules.replace(';', ', ')} |"
            )
    return "\n".join(out) + "\n"


def main():
    text = generate()
    where = OUT.relative_to(ROOT)
    if "--check" in sys.argv[1:]:
        if not OUT.exists() or OUT.read_text() != text:
            print(f"{where} is out of date: run python3 scripts/generate-data-dictionary.py", file=sys.stderr)
            return 1
        print(f"{where} is up to date")
        return 0
    OUT.write_text(text)
    print(f"wrote {where}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
