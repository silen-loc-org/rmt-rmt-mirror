object Maps {
    fun a(): String = "a"
    fun b(): String = "b"
}

inline fun pick(flag: Boolean = true) = wrap(
    if (flag) Maps.a() else Maps.b(),
    1
)

fun wrap(s: String, n: Int): String = s + n

fun first(): String = pick()

fun second(): String = pick(false)

fun main() {
    println(first())
    println(second())
}
