inline fun keep(xs: List<Int>, f: (Int) -> Boolean): List<Int> = xs.filter(f)

inline fun each(xs: List<Int>, f: (Int) -> Unit) = xs.forEach(f)

inline fun parse(xs: List<String>, f: (String) -> Int?): List<Int> = xs.mapNotNull(f)

fun main() {
    println(keep(listOf(1, 2, 3)) { it > 1 })
    each(listOf(1, 2)) { println(it + 1) }
    println(parse(listOf("1", "x")) { it.toIntOrNull() })
}
