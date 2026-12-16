class Q(val m: MutableMap<Int, Long>, val label: String) {
    constructor(seed: Long) : this(HashMap<Int, Long>().also { it[0] = 0L; it[1] = seed }, "seeded")
}

fun f(seed: Long): Int {
    val m = HashMap<Int, Long>().also { it[0] = 0L; it[1] = seed }
    return m.size
}

fun g(seed: Long): Int {
    val m = HashMap<Int, Long>().also { it[0] = 0L }
    return m.size
}

fun h(x: Int): Int {
    val l = ArrayList<Int>().also { it.add(x); it.add(1) }
    return l.size
}

fun main() {
    println(Q(3L).label)
    println(f(4L))
    println(g(5L))
    println(h(6))
}
