fun h(x: String?): String? = x

fun a(x: String?): Boolean {
    val y = 1
    return h(x)?.trim() == "*"
}

fun b(x: String?): Boolean {
    val y = 1
    val r = h(x)?.trim() == "*"
    return r
}

fun c(x: String?): Boolean {
    val y = 1
    return h(x)?.trim() != "*"
}

fun d(x: String?): String? {
    val y = 1
    return h(x)?.trim()
}

fun main() {
    println(a("x"))
    println(b("x"))
    println(c("x"))
    println(d("x"))
}
