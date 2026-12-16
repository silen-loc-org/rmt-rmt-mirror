fun withSb(): String {
    val r = with(StringBuilder()) { append("ab"); toString() }
    return r
}

fun runSb() {
    val s = run { StringBuilder().append("xy").toString() }
    println(s)
    println(s.length)
}

fun withPlain() {
    val t = with(StringBuilder()) { append("q") }
    println(t)
}

fun main() {
    val r = with(StringBuilder()) { append("a"); toString() }
    println(r)
    println(withSb())
    runSb()
    withPlain()
    val n = with(StringBuilder("hello")) { toString() }
    println(n.length)
}
