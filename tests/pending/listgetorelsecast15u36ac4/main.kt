// Row 15u36ac4: `List<String>.getOrElse` with a `String` lambda: kotlinc writes a `nop` before the result's `checkcast String`,
// marked with the call's line. Derived from kotlinc output (probe `Ql`).
fun main() {
    val i = 1
    val y = listOf("a", "b").getOrElse(i - 1) { "x" }
    println(y)
}
