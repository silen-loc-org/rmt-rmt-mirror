fun number(): Boolean = 1 is Number

fun any(): Boolean = 1 is Any

fun exact(): Boolean = 1 is Int

fun long(): Boolean = 1L is Number

fun comparable(): Boolean = 'c' is Comparable<*>

fun nullable(): Boolean = 2.5 is Number?

fun text(): Boolean = "s" is Any

fun main() {
    println(number())
    println(any())
    println(exact())
    println(long())
    println(comparable())
    println(nullable())
    println(text())
}
