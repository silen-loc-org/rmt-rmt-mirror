fun label(n: Int): String = "n=".plus(n).let { it.uppercase() }

fun fmt(a: Int, b: String): String = String.format("%d-%s", a, b)

fun count(xs: List<String>): Int = xs.joinToString(",").let { s -> s.length + 1 }

fun main() {
    println(label(1))
    println(fmt(2, "x"))
    println(count(listOf("a", "b")))
}
