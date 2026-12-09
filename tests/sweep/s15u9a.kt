fun kind(x: Any): String = when (x) {
    is Int -> "int ${x + 1}"
    is Long -> "long ${x * 2L}"
    is Double -> "double ${x / 2.0}"
    is Boolean -> "bool ${!x}"
    is Char -> "char $x"
    is Float -> "float ${x + 0.5f}"
    else -> "other"
}

fun notInt(x: Any): Boolean = x !is Int

fun main() {
    println(kind(1))
    println(kind(2L))
    println(kind(3.0))
    println(kind(true))
    println(kind('c'))
    println(kind(1.5f))
    println(kind("s"))
    println(notInt(4))
    println(notInt("t"))
}
