fun codes(s: String): List<Int> = s.map { it.code }

fun h(c: Char): Int = c.code

fun total(s: String): Int = s.map { it.code }.size

fun main() {
    println(codes("AZaz09"))
    println(h('a') + total("ab"))
}
