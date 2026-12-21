class Counter {
    var n: Int = 0
}

fun main() {
    val c = Counter()
    c.let { println(it.n) }
    val q = 4
    println(q)
}
