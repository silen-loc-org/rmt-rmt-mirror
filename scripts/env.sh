# Sourced by the scripts: load the pinned tool environment from mise when the shell does not have
# it. Without `JAVA_HOME` and the kotlinc install directory on `PATH` (mise shims are not enough),
# rmt finds neither the JDK nor the stdlib, and every fixture fails with `unresolved call` (a bare
# `scripts/corpus-fast.sh` from a shell where mise is not activated reported 0/396).
if [[ -z ${JAVA_HOME:-} ]] && command -v mise > /dev/null 2>&1; then
  eval "$(mise env -s bash)"
fi

# Print the path of a private copy of the rmt binary at $1, made for this script run and removed
# when it exits. Cargo puts `target/release/rmt` in place again on every run, even one that builds
# nothing: it removes the file, then links it again (the inode changes each time). In `mise run
# gate`, nextest's cargo runs while corpus-fast and project-fast are running, and a fixture that
# started rmt in that moment failed with `target/release/rmt: No such file or directory`. A copy
# is not touched by cargo; making it retries over that moment.
rmt_private_copy() {
  local src=$1 dir dst i
  dir=$(dirname "$src")/rmt-copies
  mkdir -p "$dir"
  dst=$dir/rmt.$$
  for i in 1 2 3 4 5 6 7 8 9 10; do
    if [[ -x "$src" ]] && cp "$src" "$dst" 2> /dev/null; then
      echo "$dst"
      return 0
    fi
    sleep 0.2
  done
  return 1
}
