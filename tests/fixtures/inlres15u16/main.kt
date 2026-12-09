fun main() {
    val s = buildString {
        append("a")
        repeat(3) { append(it) }
    }
    println(s)
    println("abc".takeIf { it.length > 2 })
    println(5.also { println("side") })
}
