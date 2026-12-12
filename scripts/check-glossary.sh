#!/usr/bin/env sh
set -eu

# Check source and test files for unambiguous avoided terms from GLOSSARY.md.
PATTERN='\b(director|moderator|admin|puppet|performer|human skeleton|full rig|blob rig|simple rig|fallback skeleton|player avatar|tv view|scene mode|game mode)\b'

if grep -rnE -i "$PATTERN" src/ web/src/ web/tests/; then
  echo "error: avoided GLOSSARY.md term found in source or tests" >&2
  exit 1
fi
