// `also` (stdlib, inline) whose lambda ends with an index assignment (`it[k] = v`, an inline `set`), in a
// constructor and in a function, plus a lambda that ends with a plain call.
class Table(val m: MutableMap<Int, Long>, val label: String) {
    constructor(seed: Long) : this(HashMap<Int, Long>().also { it[0] = 0L; it[1] = seed }, "seeded")
}

fun build(seed: Long): Int {
    val m = HashMap<Int, Long>().also { it[0] = 0L; it[1] = seed; it[2] = seed * 2 }
    return m.size
}

fun single(seed: Long): Long {
    val m = HashMap<Int, Long>().also { it[7] = seed }
    return m[7] ?: -1L
}

fun listed(x: Int): Int {
    val l = ArrayList<Int>().also { it.add(x); it.add(1) }
    return l.size
}

fun main() {
    val t = Table(3L)
    println("${t.label} ${t.m[1]} ${t.m.size}")
    println(build(4L))
    println(single(5L))
    println(listed(6))
}
