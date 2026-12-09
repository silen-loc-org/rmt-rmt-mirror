fun main() {
    var c = 3
    val g = { c = c + 1 }
    g()
    println(c)
    println(maxOf(c, 10))
}
