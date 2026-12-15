fun median(xs: List<Int?>): Double? {
    val known = xs.filterNotNull().sorted()
    if (known.isEmpty()) return null
    val mid = known.size / 2
    return if (known.size % 2 == 0) (known[mid - 1] + known[mid]) / 2.0 else known[mid].toDouble()
}

fun main() {
    println(median(listOf(3, 1, 2, 10)))
}
