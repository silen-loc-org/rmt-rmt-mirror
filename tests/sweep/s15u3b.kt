// Row 15u3b: a boxed literal passed to a `Number` parameter is cast to `Number` (`narrow(3)`), and a
// `listOf<Number>` is an `Number[]`.
fun narrow(n: Number): Int = n.toInt()
fun wide(n: Number): Long = n.toLong()

fun main() {
    println(narrow(3))
    println(wide(4))
    println(narrow(2.5))
    println(listOf<Number>(3, 4).size)
}
