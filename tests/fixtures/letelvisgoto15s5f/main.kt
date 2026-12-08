fun <OUT> g(out: OUT, t: String): String = out?.let { t } ?: ""

fun f(a: String?, t: String): String = a?.let { t } ?: ""

fun h(a: String?, t: String?): String = a?.let { t } ?: ""

fun <OUT> k(out: OUT, op: (OUT, String) -> String): String = op(out, "y")

fun main() {
    println(g<String?>("x", "y"))
    println(f("x", "y"))
    println(h("x", null))
    println(k<String?>(null) { out, t -> out?.let { t } ?: "" })
}
