// Row 15u36ac3: `IntArray.getOrElse` with an `Int` lambda stored to a local: kotlinc writes `iconst_1; nop; istore_2`, with the
// line marked again at the `istore`. Derived from kotlinc output (probe `Qm`).
fun main() {
    val acc = IntArray(3)
    val i = 1
    val y = acc.getOrElse(i - 1) { 1 }
    println(y)
}
