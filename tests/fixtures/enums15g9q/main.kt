import java.util.Locale.ROOT

@Suppress("unused")
class A(val x: Int = 1)

@Suppress("unused")
data class B(val x: Int = 2) {
    fun f() = x
}

class C
@Suppress("unused") constructor(val y: Int = 3)

enum class Colour { Default, Red }

private fun Colour.pseudo() = if (this == Colour.Default) "" else "[${name.lowercase(ROOT)}]"

internal const val reset = "\u001B[0m"

fun main() {
    println(A().x + B().f() + C().y)
    println(Colour.Red.pseudo() + Colour.Default.pseudo() + reset)
}
