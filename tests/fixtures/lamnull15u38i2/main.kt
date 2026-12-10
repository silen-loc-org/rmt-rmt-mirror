fun main() {
    println(generateSequence { 7 }.take(3).sum())
    val f: (Int) -> Int? = { it + 1 }
    println(f(2))
    val g: () -> Long? = { 5L }
    println(g())
    val h: (Int) -> Boolean? = { it > 1 }
    println(h(2))
    println(generateSequence(1) { it + 1 }.take(3).toList())
}
