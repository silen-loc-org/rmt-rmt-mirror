data class Record(val id: Int, val label: String, val weight: Double)

fun main() {
    val xs = listOf(Record(1, "a", 2.0), Record(2, "b", 3.5))
    val m = xs.maxOf { it.weight.toDouble() }
    println("max=$m")
    val n = xs.minOf { it.weight }
    println("min=$n")
    val s = xs.maxOf { it.weight * 1.0 }
    println(s)
}
