fun f(): String {
    lateinit var s: String
    val g = { s }
    s = "x"
    println(s)
    println(g())
    return s
}

fun fib(): Long {
    lateinit var f: (Int) -> Long
    f = { n -> if (n < 2) n.toLong() else f(n - 1) + f(n - 2) }
    return f(10)
}

fun main() {
    println(f())
    println(fib())
}
