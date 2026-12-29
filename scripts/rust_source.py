"""Identify test-only Rust items for arithmetic review and line coverage."""

import re

# The top-level test items in this tree are rustfmt modules, helper functions and
# array constants. Require a matching unindented terminator. Leave unfamiliar
# shapes in the review rather than losing the production code that follows.
TEST_ITEM = re.compile(
    r"^#\[cfg\(test\)\]\n(?:pub(?:\(\w+\))? )?"
    r"(?:(?:mod|(?:async )?fn) [^\n{};]*\{\n.*?^\}|const [^\n]+ = \[\n.*?^\];)$",
    re.MULTILINE | re.DOTALL,
)
