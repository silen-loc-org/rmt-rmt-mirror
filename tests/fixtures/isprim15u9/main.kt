fun f(x: Any): String = when (x) { is Int -> "int ${x + 1}"; is String -> "str ${x.length}"; else -> "other" }

fun main() {
    println(f(1))
    println(f("ab"))
    println(f(2.0))
}
