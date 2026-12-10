// Row 15u36ac: `LongArray.getOrElse` with a `Long` lambda, an inlined body whose primitive `return` follows the lambda's
// unboxed `invoke` (`checkcast Number; longValue; lreturn`), keeps its `nop` before the value's store, and the value
// is marked again after that `nop` (its `lstore` and `lastore`). Derived from kotlinc output.
fun main() {
    val acc = LongArray(3)
    val i = 1
    val y = acc.getOrElse(i - 1) { 1L }
    println(y)
    acc[i] = acc.getOrElse(i - 1) { 1L }
    println(acc.toList())
    println(acc.getOrElse(i - 1) { 1L })
}
