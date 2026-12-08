fun a(s: String?): Boolean = s.isNullOrBlank()

fun b(s: String?): String {
    if (!s.isNullOrBlank()) return s
    return "x"
}

fun c(s: String?): String {
    if (!s.isNullOrBlank()) return "y"
    return "x"
}

fun d(s: String?): Int {
    if (!s.isNullOrEmpty()) return s.length
    return 0
}

fun main() {
    println(a(null))
    println(b("q"))
    println(c("q"))
    println(d("q"))
}
