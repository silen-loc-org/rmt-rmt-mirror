class BD<I, O>(val asOut: (I) -> O, val asIn: (O) -> I)

fun ro() = BD(::Regex, Regex::pattern)

fun main() {
    println(ro().asOut)
}
