class Counter {
    var n: Int = 0
}

fun main() {
    val c = Counter()
    with(c) { n = 3 }
    println(c.n)
}
