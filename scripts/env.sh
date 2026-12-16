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

# Compile the modules of a job file with `rmt -Xrmt-batch` (one module per line, its arguments
# separated by tabs) and print each module's result line (`ok <destination>` or
# `error <destination>: <message>`). One process compiles many modules on one classpath, so the
# library classes every module reads are read once per process, not once per module. The jobs are
# dealt round-robin into four chunks per core, which the cores take as they finish (the efficiency
# cores of an Apple chip are slower: ten equal chunks left the performance cores idle at the end).
# usage: rmt_batch <rmt> <jobs-file>
rmt_batch() {
  local rmt=$1 jobs=$2 cores chunks i
  cores=$(getconf _NPROCESSORS_ONLN)
  chunks=$((cores * 4))
  awk -v n="$chunks" -v base="$jobs" '{ print > (base "." (NR % n)) }' "$jobs"
  for ((i = 0; i < chunks; i++)); do [[ -f $jobs.$i ]] && echo "$jobs.$i"; done |
    xargs -P "$cores" -I{} sh -c '"$0" -Xrmt-batch "$1" > "$1.out" 2> "$1.err"' "$rmt" {}
  for ((i = 0; i < chunks; i++)); do
    [[ -f $jobs.$i.out ]] && cat "$jobs.$i.out"
    rm -f "$jobs.$i" "$jobs.$i.out" "$jobs.$i.err"
  done
}
