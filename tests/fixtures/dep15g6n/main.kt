@Deprecated("plain")
fun plain(): Int = 1

@Deprecated(message = "named", replaceWith = ReplaceWith("fresh()"))
fun named(x: String): String = x + "!"

fun fresh(): Int = 3

class Box(val v: Int) {
    @Deprecated("member", ReplaceWith("value()"))
    fun old(): Int = v * 2

    fun value(): Int = v + 1
}

fun main() {
    println(plain())
    println(named("a"))
    println(Box(2).old())
    println(fresh())
}
