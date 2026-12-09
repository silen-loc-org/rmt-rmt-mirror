// A `for` over a progression value that a call returns, other than an `IntRange` (row 15r45a2b1, probe v6): a `LongRange`,
// a `CharRange`, an `IntProgression` (read through `getStep`), a `LongProgression` and a `CharProgression`. kotlinc stores the
// call's value in a temporary, then reads `getFirst`, `getLast` (and `getStep` for a progression that is not a range).
fun lr(): LongRange = 1L..5L
fun cr(): CharRange = 'a'..'e'
fun ip(): IntProgression = 0..10 step 3
fun lp(): LongProgression = 1L..9L step 2
fun cp(): CharProgression = 'e' downTo 'a' step 2
fun a() { for (x in lr()) print(x); println() }
fun b() { for (c in cr()) print(c); println() }
fun c() { for (i in ip()) print(i); println() }
fun d() { for (x in lp()) print(x); println() }
fun e() { for (c in cp()) print(c); println() }
fun f(): IntRange = 2..4
fun g() { var t = 0; for (i in f()) t += i; println(t) }
fun main() { a(); b(); c(); d(); e(); g() }
