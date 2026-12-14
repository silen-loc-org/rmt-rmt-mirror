// A lambda parameter of a user inline function passed by name to library inline functions (`xs.map(f)`,
// `filter`, `forEach`, `mapNotNull`), with lambda literals and function references at the call sites.
inline fun pick(xs: List<Int>, f: (Int) -> String): List<String> = xs.map(f)

inline fun keep(xs: List<Int>, f: (Int) -> Boolean): List<Int> = xs.filter(f)

inline fun each(xs: List<Int>, f: (Int) -> Unit) = xs.forEach(f)

inline fun parse(xs: List<String>, f: (String) -> Int?): List<Int> = xs.mapNotNull(f)

fun show(i: Int): String = "s$i"

fun twice(i: Int): String = "t${i * 2}"

fun main() {
    println(pick(listOf(1, 2)) { "v" + it })
    println(pick(listOf(3, 4), ::show))
    println(keep(listOf(1, 2, 3)) { it > 1 })
    each(listOf(1, 2)) { println(it + 1) }
    println(parse(listOf("1", "x", "7")) { it.toIntOrNull() })
    println(pick(listOf(5), ::twice))
}
