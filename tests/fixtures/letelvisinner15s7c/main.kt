fun g(a: String, b: String): String = a + b

fun w4(m: String?, raw: String?, path: String) = m?.let { g("x", raw?.let { r -> r } ?: path) }
fun w6(m: String?, raw: String?, path: String) = m?.let { raw?.let { r -> r } ?: path }
fun w7(raw: String?, path: String) = run { g("x", raw?.let { r -> r } ?: path) }
fun w8(m: String, raw: String?, path: String) = m.let { raw?.let { r -> r } ?: path }
fun w10(m: String, raw: String?) = m.let { raw?.let { it } ?: "" }
fun w11(m: String, raw: String?) = m.let { x -> raw?.let { x } ?: "" }
fun a8(o: String?): String = o?.let { it } ?: ""

fun main() {
    println(w4("m", null, "p") + w6("m", "r", "p") + w7(null, "p") + w8("m", "r", "p") + w10("m", null) + w11("m", "r") + a8(null))
}
