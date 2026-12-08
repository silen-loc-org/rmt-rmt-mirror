fun single(xs: List<String>): String? = xs.firstOrNull()

fun findQ(xs: List<String>): Double = single(xs)?.toDoubleOrNull() ?: 1.0

fun main() {
    println(findQ(listOf("0.5")))
}
