// Row 15u39a3: the `it` of `?.let { }` after an inline `maxByOrNull { }` takes slot 10 in rmt, 11 in kotlinc (c29, line 71).
fun main() {
    val xs = listOf(3, 9)
    println(xs.maxByOrNull { it }?.let { "m $it" })
}
