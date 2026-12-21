class Counter {
    var n: Int = 0
}

fun main() {
    val c = Counter()
    c.let { it.n = 3 }
    println(c.n)
}
