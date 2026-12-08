fun a(l: List<String>): Pair<String, String?> = l.elementAt(0) to l.elementAtOrNull(1)

fun b(l: List<String>): Pair<String, String?> = l.first() to l.getOrNull(1)

fun c(s: String): Pair<String, String?> = s.split("=", limit = 2).let { l -> l.elementAt(0) to l.elementAtOrNull(1) }

fun d(s: String): Pair<String, String?> = s.split("=", limit = 2).map { it.trim() }.let { l -> l.elementAt(0) to l.elementAtOrNull(1) }

fun main() {
    val l = listOf("x", "y")
    println(a(l))
    println(b(l))
    println(c("k=v"))
    println(d("k = v"))
}
