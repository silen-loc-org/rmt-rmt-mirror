// Row 15u36ac5: the `z27` shape (`acc[i] = acc.getOrElse(..) { 1L } * (..)`) followed by a `let`: kotlinc's `$i$a$-let` local is
// slot 8 and `it` slot 7 after the `getOrElse` stores (rmt 7 and 6). Derived from kotlinc output (probe `Qg` with the `z27` statements).
fun main() {
    val acc = LongArray(3)
    val i = 1
    acc[i] = acc.getOrElse(i - 1) { 1L } * 5L
    println(acc.toList())
    val z = i.let { 1L } * 5L
    println(z)
}
