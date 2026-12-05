private val delimiters = Regex("[;]")

fun a(s: String): String = delimiters.replace(s) { "x" }

fun b(s: String, r: Regex): String = r.replace(s) { "x" }

fun c(s: String): String = Regex("[,]").replace(s) { "x" }

fun d(s: String): String = s.replace(delimiters) { "y" }

fun e(s: String): String = delimiters.replace(s, "z")

fun main() {
    println(a("a;b"))
    println(b("a;b", delimiters))
    println(c("a,b"))
    println(d("a;b"))
    println(e("a;b"))
}
