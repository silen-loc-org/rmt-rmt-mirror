class A(val m: MutableMap<Int, Long>) {
    constructor(seed: Long) : this(HashMap<Int, Long>().also { it[0] = seed })
    init { require(m.isEmpty()) { "e" } }
}

class B(val s: String, val n: Int) {
    constructor(k: Int) : this(listOf(k, k + 1).map { "v$it" }.joinToString(","), k.also { })
}

class C(val xs: List<Int>, val tag: String) {
    constructor(a: Int, b: Int) : this(listOf(a, b).filter { it > 0 }, "t${a + b}")
    constructor(z: String) : this(mutableListOf<Int>().apply { add(z.length) }, z.uppercase())
}

fun main() {
    println(A(3L).m.size)
    println(A(4L).m[0])
    println(B(5).s + "|" + B(5).n)
    println(C(1, 2).xs.toString() + C(1, 2).tag)
    println(C(-1, 2).xs.toString() + C(-1, 2).tag)
    println(C("abc").xs.toString() + C("abc").tag)
}
