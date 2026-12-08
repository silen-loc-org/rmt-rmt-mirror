fun f(p: Pair<String, String?>): String = p.second ?: ""

fun g(p: Pair<String, String?>): Int = p.second?.length ?: 0

class Holder(val s: String?)

fun h(p: Holder): String = p.s ?: ""

fun k(headers: List<Pair<String, String?>>, out: MutableList<String>) {
    for (p in headers) out.add(p.second ?: "")
}

fun main() {
    println(f(Pair("a", null)))
    println(g(Pair("a", null)))
    println(h(Holder(null)))
    k(listOf(), mutableListOf())
}
