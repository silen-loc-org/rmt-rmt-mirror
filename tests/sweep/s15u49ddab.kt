fun main() {
    val r = with(listOf("a", "bb")) { size }
    println(r)
    val t = with(listOf("a", "bb")) { toString() }
    println(t.length)
    val u = with(listOf(1, 2, 3)) { sum() }
    println(u)
}
