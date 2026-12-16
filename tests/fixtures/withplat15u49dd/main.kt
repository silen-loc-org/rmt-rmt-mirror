fun withSb() {
    val r = with(StringBuilder()) { append("a"); toString() }
    println(r)
}

fun runSb() {
    val s = run { StringBuilder().toString() }
    println(s)
}

fun withLen() {
    val u = with(StringBuilder()) { append("b"); toString() }
    println(u.length)
}

fun withPlain() {
    val t = with(StringBuilder()) { toString() }
    println(t)
}

fun main() {
    withSb()
    runSb()
    withLen()
    withPlain()
}
