package p

class P(val name: String) {
    fun v(): String = "$name=1"
    fun r(h: String): String = h.split(",")
        .map { it.trim() }
        .filterNot { it.startsWith(name) }.plusElement(v())
        .joinToString(", ")
}
fun f(xs: List<String>, n: String) = xs.filterNot { it.startsWith(n) }.plusElement(n)
