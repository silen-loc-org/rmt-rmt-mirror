fun next(counts: LinkedHashMap<String, Int>): Int = counts.values.maxByOrNull { it }!! + 1

fun main() {
    println(next(linkedMapOf("a" to 3, "b" to 7)))
}
