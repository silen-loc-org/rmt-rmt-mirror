class Counter {
    var n: Int = 0
}

fun main() {
    val c = Counter()
    c.let { it.n = 3 }
    println(c.n)
    val d = Counter()
    d.let { println(it.n) }
    val q = 4
    println(q)
    val s = "a"
    s.let { println(it) }
    val r = 2
    println(r)
}
