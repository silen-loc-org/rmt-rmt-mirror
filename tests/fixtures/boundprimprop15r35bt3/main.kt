import kotlin.math.sign
import kotlin.reflect.KProperty0

fun takeFn(f: () -> Int): Int = f()

inline fun <R> runIt(f: () -> R): R = f()

fun main() {
    val c = 'a'
    println(takeFn(c::code))
    println(runIt(c::code))
    val s = "hello"
    println(takeFn(s::length))
    val n = -5
    println(takeFn(n::sign))
    val f: KProperty0<Int> = c::code
    println(f())
}
