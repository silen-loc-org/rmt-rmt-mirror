# Sourced by the scripts: load the pinned tool environment from mise when the shell does not have
# it. Without `JAVA_HOME` and the kotlinc install directory on `PATH` (mise shims are not enough),
# rmt finds neither the JDK nor the stdlib, and every fixture fails with `unresolved call` (a bare
# `scripts/corpus-fast.sh` from a shell where mise is not activated reported 0/396).
if [[ -z ${JAVA_HOME:-} ]] && command -v mise > /dev/null 2>&1; then
  eval "$(mise env -s bash)"
fi
