class Q(val m: MutableMap<Int, Long>, val label: String) {
    constructor(seed: Long) : this(HashMap<Int, Long>().also { it[1] = seed }, "seeded")
}

fun f(seed: Long): Int {
    val m = HashMap<Int, Long>().also { it[1] = seed }
    return m.size
}

fun g(s: Long): Int {
    val m = HashMap<Int, Long>()
    m.also { it[1] = s }
    return m.size
}

fun c(s: Long): Int {
    val m = HashMap<Int, Long>()
    m.apply { this[1] = s }
    return m.size
}

fun d(s: Long): Int {
    val m = HashMap<Int, Long>()
    val r = m.also { it.set(1, s) }
    return r.size
}

fun h(x: Int): Int {
    val l = ArrayList<Int>().also { it.add(x); it.add(1) }
    return l.size
}

fun main() {
    println(Q(3L).label)
    println(f(4L))
    println(g(5L))
    println(c(6L))
    println(d(7L))
    println(h(8))
}
