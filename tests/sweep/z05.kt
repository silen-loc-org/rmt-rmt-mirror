// Int? as a local, a parameter, a return value: ?:, !!, ?., smart casts after null checks.
fun parse(s: String): Int? = s.toIntOrNull()

fun addOpt(a: Int?, b: Int): Int = if (a == null) b else a + b

fun half(n: Int?): Int? {
    if (n == null) return null
    return n / 2
}

fun main() {
    var acc: Int? = null
    for (s in listOf("3", "x", "10")) {
        val v = parse(s)
        if (v != null) acc = (acc ?: 0) + v
    }
    println(acc)
    println(addOpt(null, 5))
    println(addOpt(7, 5))
    val h: Int? = half(9)
    println(h)
    println(half(null) ?: -1)
    val k: Int? = 42
    println(k!! + 1)
    val m: Int? = acc
    if (m != null && m > 10) println("big $m")
    println(k?.plus(1) ?: 0)
    val z: Int? = null
    println(z?.times(2) ?: 0)
    var counter: Int? = 0
    counter = counter!! + 1
    counter = counter?.inc()
    println(counter)
    println(listOf(1, null, 3).sumOf { it ?: 0 })
    val p: Int = half(8) ?: 0
    println(p * 3)
    val q: Int? = if (p > 2) p else null
    println(q?.let { it + 100 })
}
