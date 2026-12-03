fun a(x: String?): String = x ?: error("missing value")

fun b(x: String?): String {
    val y = x ?: error("missing value")
    return y
}

fun main() {
    println(a("x"))
    println(b("y"))
}
