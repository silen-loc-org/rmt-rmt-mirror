class N(val s: String) {
    fun n(x: Int): N = this
}

fun a(m: MutableMap<String, N>, k: String): N = m.getOrPut(k) { N(k) }

fun b(m: MutableMap<String, N>, k: String): N = m.getOrPut(k) { N(k) }.n(1)

fun c(m: MutableMap<String, N>, k: String): N {
    val x = m.getOrPut(k) { N(k) }
    return x
}

fun d(m: MutableMap<String, N>, k: String): String = id(m.getOrPut(k) { N(k) }, 1)

fun id(n: N, i: Int): String = n.s

fun e(m: java.util.HashMap<String, N>, k: String): N = m.getOrPut(k) { N(k) }

fun f(m: java.util.LinkedHashMap<String, N>): N = m.getOrPut("") { N("") }

fun g(m: java.util.TreeMap<String, N>): N = m.getValue("k")

fun h(l: ArrayList<String>): String = l.first()

fun main() {
    val m = mutableMapOf<String, N>()
    println(a(m, "x").s + b(m, "y").s + c(m, "z").s + d(m, "w") + h(arrayListOf("q")))
}
