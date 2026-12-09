// A `Char` `..` or `until` with a last that is a parameter (row 15r45c1a): kotlinc's counted loop with a guard at the
// head (`iload; iload; if_icmpgt` skips an empty range, the step is `iconst_1; iadd; i2c`). Probes d7, d8, c1 (n below
// 'a': no iteration). Not an unguarded do-while, as row 15r45c1a's note said: the guard is there.
fun a(n: Char) { for (c in 'a'..n) print(c); println() }
fun b(n: Char) { for (c in 'a' until n) print(c); println() }
fun c(n: Char) { var t = 0; for (c in 'b'..n) t += c.code; println(t) }
fun d(n: Char) { for (c in 'a'..n step 1) print(c); println() }
fun main() {
    a(' ')
    a('c')
    b('c')
    c('e')
    d('c')
}
