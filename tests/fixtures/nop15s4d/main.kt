fun f(l: List<String>) = l.map { it.split("=").let { p -> p[0] to p.getOrNull(1) } }

fun g(l: List<String>) = l
    .map { it.trimStart() }
    .map { attrString -> attrString.split("=").let { it[0] to it.getOrNull(1) } }

fun main() {
    println(f(listOf("a=b")))
    println(g(listOf(" a=b")))
}
