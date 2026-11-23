class BD(val a: String)

fun regex(pattern: String) = pattern.toRegex().run { BD(pattern) }

fun plain(pattern: String) = pattern.toRegex()

fun main() {
    println(regex("a").a)
    println(plain("b"))
}
