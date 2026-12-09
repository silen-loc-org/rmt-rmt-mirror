fun main() {
    val a = arrayOf<Any>(1, 2, 3)
    a[0] = "x"
    println(a[0])
    val b: Array<Any> = arrayOf(1, 2)
    b[1] = "y"
    println(b.joinToString())
    val c: Array<CharSequence> = arrayOf("a")
    c[0] = StringBuilder("b")
    println(c[0])
    val d = arrayOf<Number>(1, 2.0)
    println(d.size)
    val e = arrayOf<Any?>(null, 1)
    e[0] = "z"
    println(e[0])
    val l = listOf<Any>(1, "a")
    println(l)
    val m = mutableListOf<Any>(1)
    m.add("q")
    println(m)
}
