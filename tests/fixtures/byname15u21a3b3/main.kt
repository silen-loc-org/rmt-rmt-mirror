inline fun pick(xs: List<Int>, f: (Int) -> String): List<String> = xs.map(f)

fun show(i: Int): String = "s$i"

fun main() {
    println(pick(listOf(1, 2), ::show))
}
