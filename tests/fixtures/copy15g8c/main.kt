class BD<I, O>(val asOut: (I) -> O, val asIn: (O) -> I)

enum class Color { RED, GREEN }

object SB {
    inline fun <reified T : Enum<T>> ci() = BD<String, T>({ text -> enumValues<T>().first { it.name.equals(text, ignoreCase = true) } }, Enum<T>::name)
}

fun main() {
    println(SB.ci<Color>().asIn(Color.RED))
}
