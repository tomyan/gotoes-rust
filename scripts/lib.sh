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

# TEST_ATTRIBUTE_PATTERN: an attribute or macro that makes a test, as the
# structure check and the commit rules recognise it (grep -E). A line that is
# only #[cfg(test)] matches and makes no test; each caller leaves it out.
TEST_ATTRIBUTE_PATTERN='#!?\[.*\b(test|rstest|proptest|test_case|quickcheck)\b|\bproptest!'

# is_factory_file PATH: the gate's own configuration. Only a factory: commit
# may change it, so that a refactoring cannot loosen the checks it runs under.
# package.json and package-lock.json pin the workers stage's wrangler.
is_factory_file() {
  case "$1" in
    scripts/*|.github/*|.config/*|.cargo/*|.claude/*|deny.toml|rust-toolchain.toml) return 0 ;;
    package.json|package-lock.json) return 0 ;;
    clippy.toml|.clippy.toml|rustfmt.toml|.rustfmt.toml) return 0 ;;
    */clippy.toml|*/.clippy.toml|*/rustfmt.toml|*/.rustfmt.toml) return 0 ;;
    *) return 1 ;;
  esac
}

# workspace_lints COMMIT: the [workspace.lints] table of the root manifest at
# COMMIT, in a canonical form, or nothing when there is no manifest.
workspace_lints() {
  git show "$1:Cargo.toml" 2>/dev/null | python3 -c '
import json, sys, tomllib
print(json.dumps(tomllib.loads(sys.stdin.read()).get("workspace", {}).get("lints", {}), sort_keys=True))' 2>/dev/null || true
}

# base_commit: where this branch left main. Fails hard when origin/main is
# missing or does not contain the factory, rather than measuring against
# FACTORY_BASE: that fallback mutated and checked every slice ever written
# (FACTORY.md, "Defects found in the factory"). Callers assign the result to
# a variable first, so that set -e stops the script on the failure.
base_commit() {
  local base
  if ! base=$(git merge-base HEAD origin/main 2>/dev/null); then
    echo "gate: no origin/main to measure this branch against; run: git fetch origin main" >&2
    return 1
  fi
  if ! git merge-base --is-ancestor "$FACTORY_BASE" "$base" 2>/dev/null; then
    echo "gate: origin/main ($(git rev-parse --short origin/main)) does not contain the factory base ${FACTORY_BASE:0:7}; fetch origin main" >&2
    return 1
  fi
  echo "$base"
}
