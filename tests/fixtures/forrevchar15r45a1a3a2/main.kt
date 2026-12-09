// A reversed `Char` progression whose bounds are not locals or constants (row 15r45a1a3a2): both ends are calls
// (`(f()..h()).reversed()`: the reversed last `f()` is stored in a temporary first, then the counter `h()`), or the first is a
// local and the end a call (`(k..g()).reversed()`: the counter `g()`, the local read in place). Probes a1, a6, and a
// local-start probe. Each is `Kind::Down`: guard `last > counter` at the head, tail `counter == last`, step `iconst_m1; iadd; i2c`.
fun f(): Char = 'a'
fun h(): Char = 'e'
fun g(): Char = 'c'
fun a() { for (c in (f()..h()).reversed()) print(c); println() }
fun b(k: Char) { for (c in (k..g()).reversed()) print(c); println() }
fun c(k: Char) { var t = 0; for (c in (f()..k).reversed()) t += c.code; println(t) }
fun main() { a(); b('a'); c('d') }
