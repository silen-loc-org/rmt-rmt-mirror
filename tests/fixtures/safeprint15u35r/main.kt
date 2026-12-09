fun pick(n: Int): String? = if (n > 0) "p" else null

fun main() {
    val maybe: String? = pick(0)
    println(maybe?.uppercase())
    println(pick(1)?.uppercase())
    println(maybe?.length)
    println(null)
}
