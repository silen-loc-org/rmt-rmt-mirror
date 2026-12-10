// Row 15u39j2: a lambda whose parameter is `Nothing` (`T` of `Bad : Box<Nothing>`, c21): refused by the frame writer (row 15r44c7c).
open class Box<out T>(val v: T)

class Bad : Box<Nothing>(throw RuntimeException("x"))

fun <T, R> Box<T>.m(f: (T) -> R): R = f(v)

fun main() {
    println(f<Nothing, Int>(TODO()) { 1 })
}

fun <T, R> f(x: T, g: (T) -> R): R = g(x)
