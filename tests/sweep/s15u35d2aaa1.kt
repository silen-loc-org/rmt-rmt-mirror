fun main() {
    val counts = mutableMapOf<Int, Int>()
    println(counts.values.maxByOrNull { it } ?: 0)
    println(counts.maxByOrNull { it.value }?.value)
}
