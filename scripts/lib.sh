# Shared by the gate scripts.

# FACTORY_BASE is the last commit made before the commit rules existed.
FACTORY_BASE=b9690d5651bb93369c0a19cb133e331034eb542d

# is_test_file PATH: tests live in files the tooling can recognise by name,
# so that "this commit changed no test" is a check and not a reading.
is_test_file() {
  case "$1" in
    */tests/*|*/tests.rs|*_tests.rs|golden/*) return 0 ;;
    *) return 1 ;;
  esac
}

# base_commit: where this branch left main, or FACTORY_BASE while main has
# no factory yet.
base_commit() {
  local base
  if base=$(git merge-base HEAD origin/main 2>/dev/null) && git merge-base --is-ancestor "$FACTORY_BASE" "$base" 2>/dev/null; then
    echo "$base"
  else
    echo "$FACTORY_BASE"
  fi
}
