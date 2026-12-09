// A reversed `Long` progression whose bounds are not locals or constants (row 15r45a1a3b2): both ends are calls
// (`(f()..h()).reversed()`: the reversed last `f()` is stored in a temporary first, `lstore`, then the counter `h()`), or the
// first is a local and the end a call (`(k..g()).reversed()`). Probes a2, a5. `Kind::Down`: guard `lcmp; ifgt`, step `ldc2_w -1; ladd`.
fun f(): Long = 1L
fun h(): Long = 4L
fun g(): Long = 3L
fun a() { for (x in (f()..h()).reversed()) print(x); println() }
fun b(k: Long) { for (x in (k..g()).reversed()) print(x); println() }
fun c(k: Long) { var t = 0L; for (x in (f()..k).reversed()) t += x; println(t) }
fun main() { a(); b(2L); c(3L) }
