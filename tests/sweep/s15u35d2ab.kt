// Safe property and call on an inline call's Map.Entry result: the access line is marked before the null test.
fun main() {
    val counts = mutableMapOf<Int, Int>()
    counts[1] = 3
    counts[2] = 5
    println(counts.maxByOrNull { it.value }?.key)
    println(counts.maxByOrNull { it.value }?.toString())
    println(counts.minByOrNull { it.value }?.value)
    val empty = mutableMapOf<Int, Int>()
    println(empty.maxByOrNull { it.value }?.key)
    for (c in "hh") {
        val s = c.code
        println(s)
    }
    println(counts.maxByOrNull { it.value }?.key)
}
