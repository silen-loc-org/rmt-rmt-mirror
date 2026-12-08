fun a(xs: List<Pair<String, String?>>, name: String): String? = xs.find { it.first == name }?.second

fun b(xs: List<Pair<String, String?>>, name: String): String? = xs.first { it.first == name }.second

fun c(xs: List<Pair<String, String?>>, name: String): Pair<String, String?>? = xs.find { it.first == name }

fun d(xs: List<Pair<String, String?>>, name: String): String? = xs.firstOrNull { it.first == name }?.second
fun e(xs: List<Pair<String, String?>>, name: String): String? {
    val p = xs.find { it.first == name }
    return p?.second
}

fun f(xs: List<Pair<String, String?>>, name: String): String? {
    val p = xs.first { it.first == name }
    return p.second
}

fun main() {
    val xs = listOf("a" to "1", "b" to null)
    println(a(xs, "a"))
    println(b(xs, "b"))
    println(c(xs, "a"))
    println(d(xs, "x"))
    println(e(xs, "a"))
    println(f(xs, "a"))
}
