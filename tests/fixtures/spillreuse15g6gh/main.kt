fun d6(xs: List<String>): List<String> = xs.run { map { it.trim() }.map { it } }
fun d7(xs: List<String>): List<String> = xs.let { ys -> ys.map(String::trim).map { s -> s } }
fun d8(xs: List<String>): List<Pair<String, String>> = xs.run { map(String::trim).map { it to this[0] } }

fun main() {
    val xs = listOf(" a ", "b ")
    println(d6(xs))
    println(d7(xs))
    println(d8(xs))
}
