// Row 15u44a1aa: a `let` on a local read in place, as a `println` argument, with later locals that take its hole.
fun pick(text: String?, base: Int): Int? = text?.let { base + it.length }

fun main() {
    val a = 1
    val b: String? = listOf<String?>("hello").first()
    val n: String? = listOf<String?>(null).first()
    println(b?.let { a + it.length })
    val d = 5
    println(d)
    println(n?.let { a + it.length })
    val e = listOf(1, 2).size
    println(e + a)
    println(pick(b, 10))
    println(pick(null, 10))
}
