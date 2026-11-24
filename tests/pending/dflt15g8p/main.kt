enum class Color { RED, BLUE }

val A: (String) -> Color get() = ev()

fun k(): Color = ev<Color>()("RED")

val B = ev<Color>()

fun h(): Color {
    val c = ev<Color>(false)
    return c("RED")
}

fun main() {
    println(A("RED"))
    println(k())
    println(B("BLUE"))
    println(h())
}
