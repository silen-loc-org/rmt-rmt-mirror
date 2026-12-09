// The value of an inline `map` coerced to `Iterable` is cast before the expansion's `nop` (kotlinc
// `checkcast Iterable; nop`); rmt writes `nop; checkcast`. Pending.
fun main() {
    val matrix = listOf(listOf(1, 2, 3), listOf(4, 5, 6))
    println(matrix.flatMapIndexed { r, row -> row.map { it * (r + 1) } })
}
