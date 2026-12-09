tailrec fun constDefault(a: Int, b: Int = 5): Int = if (a == 0) b else constDefault(a - 1)

tailrec fun withDefault(a: Int, b: Int = a * 2): Int = if (a == 0) b else withDefault(a - 1)

tailrec fun strDefault(n: Int, s: String = "x"): String = if (n == 0) s else strDefault(n - 1)

fun main() {
    println(constDefault(2))
    println(withDefault(3))
    println(strDefault(2))
    println(constDefault(a = 1, b = 9))
}
