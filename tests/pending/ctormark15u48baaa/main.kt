class A(val m: MutableMap<Int, Long>) {
    constructor(seed: Long) : this(HashMap<Int, Long>().also { it[0] = seed })
    init { require(m.isEmpty()) { "e" } }
}

fun main() {
    println(A(3L).m.size)
    println(A(4L).m[0])
}
