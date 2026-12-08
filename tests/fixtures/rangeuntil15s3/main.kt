fun c(s: String): Int = (0..<s.length).count()

fun d(s: String, i: Int): String = s.slice(0..<i)

fun e(s: String): String = s.lastIndexOf('/').let { s.slice(0..<it) }

fun main() {
    println(c("abc"))
    println(d("abc", 2))
    println(e("a/b"))
}
