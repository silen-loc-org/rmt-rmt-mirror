fun safeDiv(a: Int, b: Int): Int? = if (b == 0) null else a / b
fun main() { println(safeDiv(6, 3)); println(safeDiv(1, 0)); println((safeDiv(9, 3) ?: 0) + 1) }
