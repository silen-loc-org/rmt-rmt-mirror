class Box(val m: MutableMap<Int, Long>, val tag: String) {
    constructor(seed: Long) : this(HashMap<Int, Long>().also { it[1] = seed }, "seeded")
}

fun withSeed(seed: Long): Int {
    val m = HashMap<Int, Long>().also { it[1] = seed }
    return m.size + m.getValue(1).toInt()
}

fun viaApply(s: Long): Long {
    val m = HashMap<Int, Long>()
    m.apply { this[2] = s }
    return m.getValue(2) * 2
}

fun viaSet(s: Long): Int {
    val m = HashMap<Int, Long>()
    m.also { it.set(3, s) }
    return m.size
}

fun main() {
    println(Box(9L).tag)
    println(Box(9L).m)
    println(withSeed(4L))
    println(viaApply(5L))
    println(viaSet(6L))
}
