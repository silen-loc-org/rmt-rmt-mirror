fun main() {
    val r = with(listOf("a", "bb")) { size }
    println(r)
    val t = with(listOf("a", "bb")) { toString() }
    println(t.length)
}
