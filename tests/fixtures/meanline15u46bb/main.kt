fun <T : Number> mean(xs: List<T>): Double? = if (xs.isEmpty()) null else xs.sumOf { it.toDouble() } / xs.size

fun main() {
    println(mean(listOf(1, 2)))
}
