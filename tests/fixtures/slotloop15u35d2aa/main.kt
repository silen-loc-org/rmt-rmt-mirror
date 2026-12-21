fun main() {
    val counts = mutableMapOf<Int, Int>()
    for (c in "hh") {
        val s = c.code
        println(s)
    }
    println(counts.maxByOrNull { it.value }?.key)
}
