// `step` of 1 on a `Char` or `Long` progression with constant ends (row 15r45a1a3c): the nested last-inclusive header
// (`Kind::Inclusive`), the counter copied, `iconst_1; iadd; i2c` for `Char`, and a `Long` keeps its guard. Probes c1, c2.
fun f() { for (c in 'a'..'e' step 1) print(c) }
fun g() { for (x in 1L..5L step 1) print(x) }
fun h() { print("x"); for (c in 'b'..'d' step 1) print(c) }
fun main() { f(); println(); g(); println(); h(); println() }
