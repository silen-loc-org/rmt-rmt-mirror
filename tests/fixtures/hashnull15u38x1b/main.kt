fun h(v: Any?): Int = v.hashCode()

fun s(x: String?) = x.hashCode()

fun plus(v: Any?): Int = v.hashCode() + 1

fun stmt(v: Any?) {
    v.hashCode()
}

fun tmpl(v: Any?): String = "h=${v.hashCode()}"

fun sum(m: Map<*, *>): Int {
    var t = 0
    for ((k, v) in m) {
        t = t + v.hashCode() + k.hashCode()
    }
    return t
}

fun make(n: Int): Any? = if (n > 0) n else null

fun loc(n: Int): Int {
    val x: Any? = make(n)
    return x.hashCode()
}

fun <T> gen(t: T): Int = t.hashCode()

fun <T : Any> gened(t: T): Int = t.hashCode()

fun any(a: Any): Int = a.hashCode()

fun boxed(n: Int?): Int = n.hashCode()

fun smart(v: Any?): Int = if (v != null) v.hashCode() else -1

fun main() {
    println(h(null))
    println(h("a"))
    println(s(null))
    println(s("b"))
    println(plus(null))
    stmt(null)
    println(tmpl(null))
    println(tmpl(3))
    println(sum(mapOf<String?, Any?>(null to null, "k" to null)))
    println(sum(mapOf<String, Any?>("k" to 2)))
    println(loc(0))
    println(loc(2))
    println(gen<Any?>(null))
    println(gened("x"))
    println(any("q"))
    println(boxed(null))
    println(boxed(5))
    println(smart(null))
    println(smart("z"))
}
