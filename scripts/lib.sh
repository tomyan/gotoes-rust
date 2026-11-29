# Shared by the gate scripts.

# FACTORY_BASE is the commit that created the workspace and the first gate.
# The commit rules apply to every commit after it. It is itself a factory:
# commit that added crates/ and golden/, which the rules have refused since
# a855cfb (FACTORY.md, "Defects found in the factory").
FACTORY_BASE=c5e3af9583d86fd2e889bd479660da079327e7b3

# is_test_file PATH: tests live in files the tooling can recognise by name,
# so that "this commit changed no test" is a check and not a reading.
is_test_file() {
  case "$1" in
    */tests/*|*/tests.rs|*_tests.rs|golden/*) return 0 ;;
    *) return 1 ;;
  esac
}

# is_factory_file PATH: the gate's own configuration. Only a factory: commit
# may change it, so that a refactoring cannot loosen the checks it runs under.
is_factory_file() {
  case "$1" in
    scripts/*|.github/*|.config/*|.cargo/*|.claude/*|clippy.toml|deny.toml|rustfmt.toml|rust-toolchain.toml) return 0 ;;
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
