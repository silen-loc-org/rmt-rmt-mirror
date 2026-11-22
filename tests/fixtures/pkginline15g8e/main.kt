package demo.lens

class BD<I, O>(val asOut: (I) -> O, val asIn: (O) -> I)

enum class Color { RED, GREEN }

object SB {
    inline fun <reified T : Enum<T>> en() = BD<String, T>(::enumValueOf, Enum<T>::name)
}

fun main() {
    println(SB.en<Color>().asIn(Color.RED))
}
