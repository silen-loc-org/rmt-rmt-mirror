// `also` lambdas whose body is an inline `set` followed by a statement on one line: the last statement is the value's line.
class Box(val m: MutableMap<Int, Long>, val label: String) {
    constructor(seed: Long) : this(HashMap<Int, Long>().also { it[0] = 0L; it[1] = seed }, "seeded")
}

fun pair(seed: Long): Int {
    val m = HashMap<Int, Long>().also { it[0] = 0L; it[1] = seed }
    return m.size + m[1]!!.toInt()
}

fun list(x: Int): Int {
    val l = ArrayList<Int>().also { it.add(x); it.add(1) }
    return l.size
}

fun main() {
    val b = Box(7L)
    println(b.label + " " + b.m[0] + " " + b.m[1])
    println(pair(4L))
    println(list(6))
    val c = Box(9L)
    println(c.m.size)
}
