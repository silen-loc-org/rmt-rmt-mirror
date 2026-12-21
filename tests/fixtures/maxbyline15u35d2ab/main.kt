fun main() {
    val counts = mutableMapOf<Int, Int>()
    val s = 1
    counts[s] = 1
    println(counts.maxByOrNull { it.value }?.key)
}
