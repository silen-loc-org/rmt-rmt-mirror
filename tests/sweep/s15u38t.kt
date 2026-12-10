// maxOf and minOf with a Double selector that reads a Double getter, and a Double conversion on it.
data class Reading(val sensor: String, val value: Double, val count: Int)

fun main() {
    val readings = listOf(Reading("a", 2.5, 3), Reading("b", -1.25, 7), Reading("c", 9.0, 1))
    println(readings.maxOf { it.value.toDouble() })
    println(readings.minOf { it.value })
    println(readings.maxOf { it.count.toDouble() / 2 })
    println(readings.sumOf { it.value * 2 })
}
