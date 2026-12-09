// A reversed `step` of a `downTo`, and a reversed `step` of a `Char` or `Long` `..` (row 15r45a1a2c). `(a downTo b step c).reversed()`:
// the counter is `getProgressionLastElement(a, b, -c)`, the step `c` is a temporary, the loop ascends to `a` (probes k1, k2, k3, k5).
// `(0L..n step 2).reversed()` and `('a'..'e' step 2).reversed()`: the counted loop of a reversed step with a constant first (probes k4, k6).
fun a() { for (i in (10 downTo 0 step 3).reversed()) print(i); println() }
fun b(n: Int) { for (i in (n downTo 0 step 2).reversed()) print(i); println() }
fun c() { for (c in ('e' downTo 'a' step 2).reversed()) print(c); println() }
fun d(n: Long) { for (x in (0L..n step 2).reversed()) print(x); println() }
fun e() { for (x in (10L downTo 0L step 3).reversed()) print(x); println() }
fun f() { for (c in ('a'..'e' step 2).reversed()) print(c); println() }
fun main() { a(); b(9); c(); d(9L); e(); f() }
